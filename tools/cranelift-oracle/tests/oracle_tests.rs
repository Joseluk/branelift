use cranelift_oracle::{compile, corpus, interpret, object_emit, parse, x64_suite};
use std::path::PathBuf;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

#[test]
fn parse_print_valid_and_invalid_fixtures() {
    let valid = fixtures_dir().join("01_int_arithmetic.clif");
    let report = parse::parse_and_verify_file(&valid);
    assert!(report.ok, "expected valid parse/verify: {:?}", report.errors);
    assert_eq!(report.functions.len(), 11);
    assert!(report.functions.iter().all(|f| f.num_blocks >= 1 && f.num_insts >= 1));

    for invalid_name in [
        "invalid_type_mismatch.clif",
        "invalid_undefined_value.clif",
        "invalid_block_arg_mismatch.clif",
        "invalid_missing_terminator.clif",
    ] {
        let invalid = fixtures_dir().join(invalid_name);
        let neg = parse::parse_and_verify_file(&invalid);
        assert!(
            !neg.ok && !neg.errors.is_empty(),
            "expected error for negative fixture {invalid_name}, got ok={}",
            neg.ok
        );
    }
}

#[test]
fn interpret_explicit_fn_and_directives() {
    let cf = fixtures_dir().join("04_control_flow.clif");

    // Explicit --fn and --args invocation
    let direct = interpret::interpret_file(&cf, Some("fib"), Some("i64:10"));
    assert!(direct.ok, "direct interpret failed: {:?}", direct.errors);
    assert_eq!(direct.results.len(), 1);
    assert_eq!(direct.results[0].values, vec!["i64:55"]);
    assert!(direct.results[0].trap.is_none());

    // Directive mode (; run:)
    let directives = interpret::interpret_file(&cf, None, None);
    assert!(directives.ok, "directive interpret failed: {:?}", directives.errors);
    assert!(directives.results.len() >= 15);
    assert!(directives.results.iter().all(|r| r.matched == Some(true)));

    // Trap verification via explicit call and via ; trap: directive
    let traps_file = fixtures_dir().join("07_calls_and_traps.clif");
    let explicit_trap = interpret::interpret_file(&traps_file, Some("%checked_nonzero"), Some("i64:0"));
    assert!(explicit_trap.ok);
    assert!(explicit_trap.results[0].trap.is_some());

    let trap_directives = interpret::interpret_file(&traps_file, None, None);
    assert!(trap_directives.ok, "trap directives failed: {:?}", trap_directives.errors);
    assert!(trap_directives.results.iter().any(|r| r.expected_trap == Some(true) && r.trap.is_some()));
}

#[test]
fn compile_x86_64_and_aarch64_opt_levels() {
    let cf = fixtures_dir().join("04_control_flow.clif");
    for target in ["x86_64", "aarch64"] {
        for opt in ["none", "speed", "speed_and_size"] {
            let report = compile::compile_file(&cf, target, opt);
            assert!(
                report.ok,
                "compile failed for target={target} opt={opt}: {:?}",
                report.errors
            );
            assert_eq!(report.functions.len(), 5);
            for func in &report.functions {
                assert!(func.code_len > 0, "empty machine code for {}", func.name);
                assert_eq!(func.code_hex.len(), func.code_len * 2);
                assert!(func.disassembly.is_some());
            }
        }
    }
}

#[test]
fn emit_object_elf_coff_macho() {
    let calls_file = fixtures_dir().join("07_calls_and_traps.clif");
    let tmp = std::env::temp_dir().join(format!("cranelift-oracle-test-{}", std::process::id()));

    let cases = [
        ("x86_64-unknown-linux-gnu", "Elf", "test_linux.o"),
        ("x86_64-pc-windows-msvc", "Coff", "test_win.obj"),
        ("aarch64-apple-darwin", "MachO", "test_mac.o"),
    ];

    for (triple, expected_fmt, filename) in cases {
        let out_path = tmp.join(filename);
        let report = object_emit::emit_object_from_file(&calls_file, triple, "speed", &out_path);
        assert!(
            report.ok,
            "emit-object failed for {triple}: {:?}",
            report.errors
        );
        assert_eq!(report.binary_format.as_deref(), Some(expected_fmt));
        assert!(report.byte_size > 0);
        assert!(!report.sections.is_empty());
        assert!(
            report
                .symbols
                .iter()
                .any(|s| s.name.contains("sum_squares_via_call") && s.is_definition),
            "expected exported symbol sum_squares_via_call in {triple}: {:?}",
            report.symbols
        );
    }

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn x64_encode_suite_succeeds() {
    let report = x64_suite::run_x64_encode_suite("speed");
    assert!(report.ok, "x64-encode-suite failed: {:?}", report.errors);
    assert!(report.count >= 8);
    assert!(report.vectors.iter().all(|v| v.code_len > 0 && v.disassembly.is_some()));
    for category in ["arithmetic", "branches", "loops", "calls", "floating_point", "simd"] {
        assert!(
            report.vectors.iter().any(|v| v.category == category),
            "missing category {category} in x64-encode-suite"
        );
    }
}

#[test]
fn corpus_run_all_fixtures_x86_64_and_aarch64() {
    let dir = fixtures_dir();
    for target in ["x86_64", "aarch64"] {
        let report = corpus::run_corpus(&dir, target, "speed");
        assert!(
            report.ok,
            "corpus-run failed on {target}: {:?}",
            report.failures
        );
        assert_eq!(report.valid_files, 7);
        assert_eq!(report.expected_invalid_files, 4);
        assert_eq!(report.parse_verify_passed, 7);
        assert_eq!(report.interpret_passed, 7);
        assert_eq!(report.compile_passed, 7);
        assert_eq!(report.expected_invalid_caught, 4);
        assert!(report.interpret_total_checks >= 50);
    }
}
