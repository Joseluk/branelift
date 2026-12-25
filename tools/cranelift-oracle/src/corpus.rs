use crate::compile::compile_str;
use crate::interpret::interpret_str;
use crate::parse::parse_and_verify_str;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct CorpusFileResult {
    pub file: String,
    pub expected_invalid: bool,
    pub ok: bool,
    pub num_functions: usize,
    pub parse_verify_ok: bool,
    pub interpret_ok: bool,
    pub interpret_checks: usize,
    pub compile_ok: bool,
    pub total_code_bytes: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CorpusReport {
    pub ok: bool,
    pub dir: String,
    pub target: String,
    pub opt_level: String,
    pub total_files: usize,
    pub valid_files: usize,
    pub expected_invalid_files: usize,
    pub parse_verify_passed: usize,
    pub interpret_passed: usize,
    pub interpret_total_checks: usize,
    pub compile_passed: usize,
    pub expected_invalid_caught: usize,
    pub failures: Vec<String>,
    pub files: Vec<CorpusFileResult>,
}

fn collect_clif_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed to read directory {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("directory entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_clif_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("clif") {
            out.push(path);
        }
    }
    Ok(())
}

fn is_expected_invalid(path: &Path, source: &str) -> bool {
    let name_match = path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("invalid_") || n.contains("verifier_negative"));
    let comment_match = source.lines().any(|line| {
        let t = line.trim();
        t.starts_with("; expect-error")
            || t.starts_with(";; expect-error")
            || t.starts_with("; expect-verify-error")
            || t.starts_with(";; expect-verify-error")
    });
    name_match || comment_match
}

/// Run all `.clif` files under `dir` through parse + verify + interpret + compile.
pub fn run_corpus(dir: &Path, target: &str, opt_level: &str) -> CorpusReport {
    let mut clif_paths = Vec::new();
    if let Err(err) = collect_clif_files(dir, &mut clif_paths) {
        return CorpusReport {
            ok: false,
            dir: dir.display().to_string(),
            target: target.to_string(),
            opt_level: opt_level.to_string(),
            total_files: 0,
            valid_files: 0,
            expected_invalid_files: 0,
            parse_verify_passed: 0,
            interpret_passed: 0,
            interpret_total_checks: 0,
            compile_passed: 0,
            expected_invalid_caught: 0,
            failures: vec![err],
            files: Vec::new(),
        };
    }

    clif_paths.sort();

    let mut valid_files = 0;
    let mut expected_invalid_files = 0;
    let mut parse_verify_passed = 0;
    let mut interpret_passed = 0;
    let mut interpret_total_checks = 0;
    let mut compile_passed = 0;
    let mut expected_invalid_caught = 0;
    let mut failures = Vec::new();
    let mut files = Vec::with_capacity(clif_paths.len());

    for path in &clif_paths {
        let rel = path
            .strip_prefix(dir)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");

        let source = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                let msg = format!("{rel}: failed to read: {e}");
                failures.push(msg.clone());
                files.push(CorpusFileResult {
                    file: rel,
                    expected_invalid: false,
                    ok: false,
                    num_functions: 0,
                    parse_verify_ok: false,
                    interpret_ok: false,
                    interpret_checks: 0,
                    compile_ok: false,
                    total_code_bytes: 0,
                    errors: vec![msg],
                });
                continue;
            }
        };

        let expected_invalid = is_expected_invalid(path, &source);
        let pv = parse_and_verify_str(&source);

        if expected_invalid {
            expected_invalid_files += 1;
            let caught = !pv.ok;
            let mut file_errors = Vec::new();
            if caught {
                expected_invalid_caught += 1;
            } else {
                let msg = format!("{rel}: expected parse/verifier error, but succeeded");
                file_errors.push(msg.clone());
                failures.push(msg);
            }
            files.push(CorpusFileResult {
                file: rel,
                expected_invalid: true,
                ok: caught,
                num_functions: pv.functions.len(),
                parse_verify_ok: pv.ok,
                interpret_ok: false,
                interpret_checks: 0,
                compile_ok: false,
                total_code_bytes: 0,
                errors: if caught { pv.errors } else { file_errors },
            });
            continue;
        }

        valid_files += 1;
        let mut file_errors = Vec::new();
        if pv.ok {
            parse_verify_passed += 1;
        } else {
            file_errors.extend(pv.errors.iter().map(|e| format!("parse/verify: {e}")));
        }

        let interp = interpret_str(&source, None, None);
        let interpret_checks = interp.results.len();
        interpret_total_checks += interpret_checks;
        if interp.ok {
            interpret_passed += 1;
        } else {
            file_errors.extend(interp.errors.iter().map(|e| format!("interpret: {e}")));
        }

        let comp = compile_str(&source, target, opt_level);
        let total_code_bytes: usize = comp.functions.iter().map(|f| f.code_len).sum();
        if comp.ok {
            compile_passed += 1;
        } else {
            file_errors.extend(comp.errors.iter().map(|e| format!("compile: {e}")));
        }

        let file_ok = pv.ok && interp.ok && comp.ok;
        if !file_ok {
            failures.push(format!("{rel}: {}", file_errors.join("; ")));
        }

        files.push(CorpusFileResult {
            file: rel,
            expected_invalid: false,
            ok: file_ok,
            num_functions: pv.functions.len(),
            parse_verify_ok: pv.ok,
            interpret_ok: interp.ok,
            interpret_checks,
            compile_ok: comp.ok,
            total_code_bytes,
            errors: file_errors,
        });
    }

    CorpusReport {
        ok: failures.is_empty(),
        dir: dir.display().to_string(),
        target: target.to_string(),
        opt_level: opt_level.to_string(),
        total_files: clif_paths.len(),
        valid_files,
        expected_invalid_files,
        parse_verify_passed,
        interpret_passed,
        interpret_total_checks,
        compile_passed,
        expected_invalid_caught,
        failures,
        files,
    }
}
