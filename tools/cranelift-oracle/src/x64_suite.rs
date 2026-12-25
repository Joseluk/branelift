use crate::compile::{build_isa, compile_single_function};
use crate::interpret::{interpret_str, InterpretResultEntry};
use crate::parse_clif_functions;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct X64EncodeVector {
    pub name: String,
    pub category: String,
    pub clif: String,
    pub code_hex: String,
    pub code_len: usize,
    pub total_size: u32,
    pub reloc_count: usize,
    pub trap_count: usize,
    pub disassembly: Option<String>,
    pub sample_evals: Vec<InterpretResultEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct X64EncodeSuiteReport {
    pub ok: bool,
    pub target: String,
    pub opt_level: String,
    pub count: usize,
    pub vectors: Vec<X64EncodeVector>,
    pub errors: Vec<String>,
}

struct SuiteSpec {
    category: &'static str,
    clif: &'static str,
}

const SUITE_SPECS: &[SuiteSpec] = &[
    SuiteSpec {
        category: "arithmetic",
        clif: r#"
function %x64_arith_add_mul(i64, i64, i64) -> i64 {
block0(v0: i64, v1: i64, v2: i64):
    v3 = iadd v0, v1
    v4 = imul v3, v2
    v5 = isub v4, v0
    return v5
}
; run: %x64_arith_add_mul(3, 4, 5) == 32
; run: %x64_arith_add_mul(-2, 10, 3) == 26
"#,
    },
    SuiteSpec {
        category: "arithmetic",
        clif: r#"
function %x64_bitwise_shift(i64, i64) -> i64 {
block0(v0: i64, v1: i64):
    v2 = ishl v0, v1
    v3 = ushr v0, v1
    v4 = bxor v2, v3
    v5 = popcnt v4
    return v5
}
; run: %x64_bitwise_shift(0xff, 4) == 12
; run: %x64_bitwise_shift(0x1234, 2) == 8
"#,
    },
    SuiteSpec {
        category: "branches",
        clif: r#"
function %x64_branch_abs_diff(i64, i64) -> i64 {
block0(v0: i64, v1: i64):
    v2 = icmp sge v0, v1
    brif v2, block1, block2

block1:
    v3 = isub v0, v1
    jump block3(v3)

block2:
    v4 = isub v1, v0
    jump block3(v4)

block3(v5: i64):
    return v5
}
; run: %x64_branch_abs_diff(10, 3) == 7
; run: %x64_branch_abs_diff(3, 10) == 7
; run: %x64_branch_abs_diff(-5, 4) == 9
"#,
    },
    SuiteSpec {
        category: "loops",
        clif: r#"
function %x64_loop_sum(i64) -> i64 {
block0(v0: i64):
    v1 = iconst.i64 0
    v2 = iconst.i64 0
    jump block1(v1, v2)

block1(v3: i64, v4: i64):
    v5 = icmp sle v3, v0
    brif v5, block2, block3

block2:
    v6 = iadd v4, v3
    v8 = iconst.i64 1
    v7 = iadd v3, v8
    jump block1(v7, v6)

block3:
    return v4
}
; run: %x64_loop_sum(0) == 0
; run: %x64_loop_sum(10) == 55
; run: %x64_loop_sum(100) == 5050
"#,
    },
    SuiteSpec {
        category: "calls",
        clif: r#"
function %x64_call_leaf(i64) -> i64 {
block0(v0: i64):
    v3 = iconst.i64 3
    v1 = imul v0, v3
    v4 = iconst.i64 1
    v2 = iadd v1, v4
    return v2
}

function %x64_call_caller(i64, i64) -> i64 {
    fn0 = %x64_call_leaf(i64) -> i64
block0(v0: i64, v1: i64):
    v2 = call fn0(v0)
    v3 = iadd v2, v1
    return v3
}
; run: %x64_call_caller(7, 5) == 27
; run: %x64_call_caller(0, 10) == 11
"#,
    },
    SuiteSpec {
        category: "floating_point",
        clif: r#"
function %x64_fp_hypotenuse(f64, f64) -> f64 {
block0(v0: f64, v1: f64):
    v2 = fmul v0, v0
    v3 = fmul v1, v1
    v4 = fadd v2, v3
    v5 = sqrt v4
    return v5
}
; run: %x64_fp_hypotenuse(0x3.0, 0x4.0) == 0x5.0
; run: %x64_fp_hypotenuse(0x5.0, 0xc.0) == 0xd.0
"#,
    },
    SuiteSpec {
        category: "simd",
        clif: r#"
function %x64_simd_i32x4_add(i32x4, i32x4) -> i32x4 {
block0(v0: i32x4, v1: i32x4):
    v2 = iadd v0, v1
    return v2
}
"#,
    },
    SuiteSpec {
        category: "simd",
        clif: r#"
function %x64_simd_f32x4_fma_like(f32x4, f32x4, f32x4) -> f32x4 {
block0(v0: f32x4, v1: f32x4, v2: f32x4):
    v3 = fmul v0, v1
    v4 = fadd v3, v2
    return v4
}
"#,
    },
];

/// Generate the x86-64 encoding parity test suite compiled with real Cranelift.
pub fn run_x64_encode_suite(opt_level: &str) -> X64EncodeSuiteReport {
    let target = "x86_64-unknown-linux-gnu";
    let isa = match build_isa(target, opt_level) {
        Ok(isa) => isa,
        Err(err) => {
            return X64EncodeSuiteReport {
                ok: false,
                target: target.to_string(),
                opt_level: opt_level.to_string(),
                count: 0,
                vectors: Vec::new(),
                errors: vec![err],
            };
        }
    };

    let mut vectors = Vec::new();
    let mut errors = Vec::new();

    for spec in SUITE_SPECS {
        let interp = interpret_str(spec.clif, None, None);
        if !interp.ok {
            errors.extend(interp.errors);
        }

        let funcs = match parse_clif_functions(spec.clif) {
            Ok(f) => f,
            Err(err) => {
                errors.push(format!("parse error in {}: {err}", spec.category));
                continue;
            }
        };

        for func in funcs {
            let clif_text = func.display().to_string();
            let raw_name = func.name.to_string();
            let short_name = crate::strip_percent(&raw_name);
            let sample_evals: Vec<InterpretResultEntry> = interp
                .results
                .iter()
                .filter(|r| crate::strip_percent(&r.func) == short_name)
                .cloned()
                .collect();

            match compile_single_function(func, &*isa) {
                Ok(info) => {
                    vectors.push(X64EncodeVector {
                        name: info.name,
                        category: spec.category.to_string(),
                        clif: clif_text,
                        code_hex: info.code_hex,
                        code_len: info.code_len,
                        total_size: info.total_size,
                        reloc_count: info.reloc_count,
                        trap_count: info.trap_count,
                        disassembly: info.disassembly,
                        sample_evals,
                    });
                }
                Err(err) => errors.push(err),
            }
        }
    }

    X64EncodeSuiteReport {
        ok: errors.is_empty(),
        target: target.to_string(),
        opt_level: opt_level.to_string(),
        count: vectors.len(),
        vectors,
        errors,
    }
}
