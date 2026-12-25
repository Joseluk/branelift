use crate::strip_percent;
use cranelift_codegen::data_value::DataValue;
use cranelift_codegen::ir::immediates::{Ieee32, Ieee64};
use cranelift_codegen::ir::LibCall;
use cranelift_interpreter::environment::FunctionStore;
use cranelift_interpreter::interpreter::{Interpreter, InterpreterState, LibCallValues};
use cranelift_interpreter::step::ControlFlow;
use cranelift_reader::{parse_run_command, parse_test, Comparison, ParseOptions, RunCommand};
use serde::Serialize;
use smallvec::smallvec;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct InterpretResultEntry {
    pub func: String,
    pub args: Vec<String>,
    pub values: Vec<String>,
    pub trap: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_trap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterpretReport {
    pub ok: bool,
    pub results: Vec<InterpretResultEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// Format a `DataValue` consistently for machine-readable JSON comparison.
pub fn format_data_value(val: &DataValue) -> String {
    match val {
        DataValue::I8(v) => format!("i8:{v}"),
        DataValue::I16(v) => format!("i16:{v}"),
        DataValue::I32(v) => format!("i32:{v}"),
        DataValue::I64(v) => format!("i64:{v}"),
        DataValue::I128(v) => format!("i128:{v}"),
        DataValue::F16(v) => format!("f16:{v}"),
        DataValue::F32(v) => format!("f32:{}", v.as_f32()),
        DataValue::F64(v) => format!("f64:{}", v.as_f64()),
        DataValue::F128(v) => format!("f128:{v}"),
        DataValue::V128(v) => format!("v128:0x{}", crate::bytes_to_hex(v)),
        DataValue::V64(v) => format!("v64:0x{}", crate::bytes_to_hex(v)),
        DataValue::V32(v) => format!("v32:0x{}", crate::bytes_to_hex(v)),
        DataValue::V16(v) => format!("v16:0x{}", crate::bytes_to_hex(v)),
    }
}

fn parse_i128_literal(s: &str) -> Result<i128, String> {
    let clean = s.trim().replace('_', "");
    if let Some(hex) = clean
        .strip_prefix("0x")
        .or_else(|| clean.strip_prefix("0X"))
    {
        u128::from_str_radix(hex, 16)
            .map(|v| v as i128)
            .map_err(|e| format!("invalid hex integer '{s}': {e}"))
    } else if let Some(hex) = clean
        .strip_prefix("-0x")
        .or_else(|| clean.strip_prefix("-0X"))
    {
        u128::from_str_radix(hex, 16)
            .map(|v| -(v as i128))
            .map_err(|e| format!("invalid negative hex integer '{s}': {e}"))
    } else if clean == "true" {
        Ok(1)
    } else if clean == "false" {
        Ok(0)
    } else {
        clean
            .parse::<i128>()
            .map_err(|e| format!("invalid integer '{s}': {e}"))
    }
}

/// Parse a typed CLI argument list like `"i64:10,i64:20"` or `"i32:-5,f64:3.5"`.
pub fn parse_typed_args(args_str: &str) -> Result<Vec<DataValue>, String> {
    let trimmed = args_str.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    for raw in trimmed.split(',') {
        let item = raw.trim();
        if item.is_empty() {
            continue;
        }
        let (ty_str, val_str) = item
            .split_once(':')
            .ok_or_else(|| format!("expected 'type:value' format, got '{item}'"))?;
        let val = match ty_str.trim() {
            "i8" => DataValue::I8(parse_i128_literal(val_str)? as i8),
            "i16" => DataValue::I16(parse_i128_literal(val_str)? as i16),
            "i32" => DataValue::I32(parse_i128_literal(val_str)? as i32),
            "i64" => DataValue::I64(parse_i128_literal(val_str)? as i64),
            "i128" => DataValue::I128(parse_i128_literal(val_str)?),
            "f32" => {
                let f: f32 = val_str
                    .trim()
                    .parse()
                    .map_err(|e| format!("invalid f32 '{val_str}': {e}"))?;
                DataValue::F32(Ieee32::with_float(f))
            }
            "f64" => {
                let f: f64 = val_str
                    .trim()
                    .parse()
                    .map_err(|e| format!("invalid f64 '{val_str}': {e}"))?;
                DataValue::F64(Ieee64::with_float(f))
            }
            other => return Err(format!("unsupported argument type '{other}'")),
        };
        out.push(val);
    }
    Ok(out)
}

fn invoke_in_interpreter(
    env: &FunctionStore<'_>,
    func_name: &str,
    args: &[DataValue],
) -> Result<Result<Vec<DataValue>, String>, String> {
    let state = InterpreterState::default()
        .with_function_store(env.clone())
        .with_libcall_handler(|libcall: LibCall, call_args: LibCallValues| {
            use LibCall::{
                CeilF32, CeilF64, FloorF32, FloorF64, NearestF32, NearestF64, TruncF32, TruncF64,
            };
            Ok(smallvec![match (libcall, &call_args[..]) {
                (CeilF32, [DataValue::F32(a)]) => DataValue::F32(a.ceil()),
                (CeilF64, [DataValue::F64(a)]) => DataValue::F64(a.ceil()),
                (FloorF32, [DataValue::F32(a)]) => DataValue::F32(a.floor()),
                (FloorF64, [DataValue::F64(a)]) => DataValue::F64(a.floor()),
                (TruncF32, [DataValue::F32(a)]) => DataValue::F32(a.trunc()),
                (TruncF64, [DataValue::F64(a)]) => DataValue::F64(a.trunc()),
                (NearestF32, [DataValue::F32(a)]) => DataValue::F32(a.round_ties_even()),
                (NearestF64, [DataValue::F64(a)]) => DataValue::F64(a.round_ties_even()),
                _ => {
                    return Err(cranelift_interpreter::step::CraneliftTrap::User(
                        cranelift_codegen::ir::TrapCode::unwrap_user(1),
                    ));
                }
            }])
        });

    let lookup_name = if func_name.starts_with('%') {
        func_name.to_string()
    } else {
        format!("%{func_name}")
    };

    match Interpreter::new(state).call_by_name(&lookup_name, args) {
        Ok(ControlFlow::Return(results)) => Ok(Ok(results.to_vec())),
        Ok(ControlFlow::Trap(trap)) => Ok(Err(trap.to_string())),
        Ok(other) => Err(format!("unexpected control flow: {other:?}")),
        Err(err) => Err(format!("interpreter error: {err}")),
    }
}

fn data_values_bitwise_eq(actual: &[DataValue], expected: &[DataValue]) -> bool {
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.bitwise_eq(b))
}

/// Interpret a CLIF source string using either an explicit `--fn`/`--args` invocation or
/// embedded `; run:` / `; print:` / `; trap:` directives.
pub fn interpret_str(
    source: &str,
    fn_name: Option<&str>,
    args_str: Option<&str>,
) -> InterpretReport {
    let test = match parse_test(source, ParseOptions::default()) {
        Ok(t) => t,
        Err(err) => {
            return InterpretReport {
                ok: false,
                results: Vec::new(),
                errors: vec![format!("parse error: {err}")],
            };
        }
    };

    let mut env = FunctionStore::default();
    for (func, _) in &test.functions {
        env.add(func.name.to_string(), func);
    }

    let mut results = Vec::new();
    let mut errors = Vec::new();

    if let Some(target_fn) = fn_name {
        let parsed_args = match args_str {
            Some(s) => match parse_typed_args(s) {
                Ok(a) => a,
                Err(e) => {
                    return InterpretReport {
                        ok: false,
                        results,
                        errors: vec![e],
                    };
                }
            },
            None => Vec::new(),
        };

        let formatted_args: Vec<String> = parsed_args.iter().map(format_data_value).collect();
        let display_name = strip_percent(target_fn).to_string();

        match invoke_in_interpreter(&env, target_fn, &parsed_args) {
            Ok(Ok(vals)) => {
                results.push(InterpretResultEntry {
                    func: display_name,
                    args: formatted_args,
                    values: vals.iter().map(format_data_value).collect(),
                    trap: None,
                    expected: None,
                    expected_trap: None,
                    matched: None,
                });
            }
            Ok(Err(trap_msg)) => {
                results.push(InterpretResultEntry {
                    func: display_name,
                    args: formatted_args,
                    values: Vec::new(),
                    trap: Some(trap_msg),
                    expected: None,
                    expected_trap: None,
                    matched: None,
                });
            }
            Err(err) => errors.push(err),
        }

        return InterpretReport {
            ok: errors.is_empty(),
            results,
            errors,
        };
    }

    // Directive mode: parse `; run:`, `; print:`, and `; trap:` comments on each function.
    for (func, details) in &test.functions {
        for comment in &details.comments {
            let trimmed = comment.text.trim();

            // Custom directive for trap-testing fixtures: `; trap: %fn(args)`
            if let Some(rest) = trimmed
                .strip_prefix(";; trap:")
                .or_else(|| trimmed.strip_prefix("; trap:"))
            {
                let synthetic = format!("; print: {}", rest.trim());
                match parse_run_command(&synthetic, &func.signature) {
                    Ok(Some(RunCommand::Print(inv))) => {
                        let formatted_args: Vec<String> =
                            inv.args.iter().map(format_data_value).collect();
                        match invoke_in_interpreter(&env, &inv.func, &inv.args) {
                            Ok(Err(trap_msg)) => {
                                results.push(InterpretResultEntry {
                                    func: inv.func,
                                    args: formatted_args,
                                    values: Vec::new(),
                                    trap: Some(trap_msg),
                                    expected: None,
                                    expected_trap: Some(true),
                                    matched: Some(true),
                                });
                            }
                            Ok(Ok(vals)) => {
                                let formatted_vals: Vec<String> =
                                    vals.iter().map(format_data_value).collect();
                                errors.push(format!(
                                    "expected trap for %{}({}), got {:?}",
                                    inv.func,
                                    formatted_args.join(", "),
                                    formatted_vals
                                ));
                                results.push(InterpretResultEntry {
                                    func: inv.func,
                                    args: formatted_args,
                                    values: formatted_vals,
                                    trap: None,
                                    expected: None,
                                    expected_trap: Some(true),
                                    matched: Some(false),
                                });
                            }
                            Err(err) => errors.push(err),
                        }
                    }
                    Ok(_) => errors.push(format!("invalid trap directive: {trimmed}")),
                    Err(e) => errors.push(format!("failed to parse trap directive '{trimmed}': {e}")),
                }
                continue;
            }

            match parse_run_command(comment.text, &func.signature) {
                Ok(Some(RunCommand::Print(inv))) => {
                    let formatted_args: Vec<String> =
                        inv.args.iter().map(format_data_value).collect();
                    match invoke_in_interpreter(&env, &inv.func, &inv.args) {
                        Ok(Ok(vals)) => {
                            results.push(InterpretResultEntry {
                                func: inv.func,
                                args: formatted_args,
                                values: vals.iter().map(format_data_value).collect(),
                                trap: None,
                                expected: None,
                                expected_trap: None,
                                matched: None,
                            });
                        }
                        Ok(Err(trap_msg)) => {
                            errors.push(format!("unexpected trap in %{}: {trap_msg}", inv.func));
                            results.push(InterpretResultEntry {
                                func: inv.func,
                                args: formatted_args,
                                values: Vec::new(),
                                trap: Some(trap_msg),
                                expected: None,
                                expected_trap: None,
                                matched: Some(false),
                            });
                        }
                        Err(err) => errors.push(err),
                    }
                }
                Ok(Some(RunCommand::Run(inv, cmp, expected))) => {
                    let formatted_args: Vec<String> =
                        inv.args.iter().map(format_data_value).collect();
                    let formatted_expected: Vec<String> =
                        expected.iter().map(format_data_value).collect();
                    match invoke_in_interpreter(&env, &inv.func, &inv.args) {
                        Ok(Ok(vals)) => {
                            let eq = data_values_bitwise_eq(&vals, &expected);
                            let matched = match cmp {
                                Comparison::Equals => eq,
                                Comparison::NotEquals => !eq,
                            };
                            let formatted_vals: Vec<String> =
                                vals.iter().map(format_data_value).collect();
                            if !matched {
                                errors.push(format!(
                                    "mismatch in %{}({}): expected {:?}, got {:?}",
                                    inv.func,
                                    formatted_args.join(", "),
                                    formatted_expected,
                                    formatted_vals
                                ));
                            }
                            results.push(InterpretResultEntry {
                                func: inv.func,
                                args: formatted_args,
                                values: formatted_vals,
                                trap: None,
                                expected: Some(formatted_expected),
                                expected_trap: None,
                                matched: Some(matched),
                            });
                        }
                        Ok(Err(trap_msg)) => {
                            errors.push(format!(
                                "unexpected trap in %{}({}): {trap_msg}",
                                inv.func,
                                formatted_args.join(", ")
                            ));
                            results.push(InterpretResultEntry {
                                func: inv.func,
                                args: formatted_args,
                                values: Vec::new(),
                                trap: Some(trap_msg),
                                expected: Some(formatted_expected),
                                expected_trap: None,
                                matched: Some(false),
                            });
                        }
                        Err(err) => errors.push(err),
                    }
                }
                Ok(None) => {}
                Err(err) => {
                    errors.push(format!(
                        "failed to parse run directive '{}' on {}: {err}",
                        trimmed, func.name
                    ));
                }
            }
        }
    }

    InterpretReport {
        ok: errors.is_empty(),
        results,
        errors,
    }
}

/// Interpret a `.clif` file on disk.
pub fn interpret_file(
    path: &Path,
    fn_name: Option<&str>,
    args_str: Option<&str>,
) -> InterpretReport {
    match fs::read_to_string(path) {
        Ok(source) => interpret_str(&source, fn_name, args_str),
        Err(err) => InterpretReport {
            ok: false,
            results: Vec::new(),
            errors: vec![format!("failed to read {}: {err}", path.display())],
        },
    }
}
