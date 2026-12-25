use crate::parse_clif_functions;
use cranelift_codegen::settings::{self, Flags};
use cranelift_codegen::verify_function;
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct ParsedFunctionInfo {
    pub name: String,
    pub clif: String,
    pub num_blocks: usize,
    pub num_insts: usize,
    pub num_values: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParsePrintReport {
    pub ok: bool,
    pub functions: Vec<ParsedFunctionInfo>,
    pub errors: Vec<String>,
}

/// Parse a CLIF source string, run Cranelift's verifier on every function, and collect stats.
pub fn parse_and_verify_str(source: &str) -> ParsePrintReport {
    let funcs = match parse_clif_functions(source) {
        Ok(funcs) => funcs,
        Err(err) => {
            return ParsePrintReport {
                ok: false,
                functions: Vec::new(),
                errors: vec![format!("parse error: {err}")],
            };
        }
    };

    let flags = Flags::new(settings::builder());
    let mut functions = Vec::with_capacity(funcs.len());
    let mut errors = Vec::new();

    for func in &funcs {
        let name = func.name.to_string();
        let clif = func.display().to_string();
        let num_blocks = func.layout.blocks().count();
        let num_insts = func
            .layout
            .blocks()
            .map(|b| func.layout.block_insts(b).count())
            .sum();
        let num_values = func.dfg.num_values();

        if let Err(verifier_errors) = verify_function(func, &flags) {
            for err in verifier_errors.0 {
                errors.push(format!("{name}: {err}"));
            }
        }

        functions.push(ParsedFunctionInfo {
            name,
            clif,
            num_blocks,
            num_insts,
            num_values,
        });
    }

    ParsePrintReport {
        ok: errors.is_empty(),
        functions,
        errors,
    }
}

/// Parse and verify a `.clif` file on disk.
pub fn parse_and_verify_file(path: &Path) -> ParsePrintReport {
    match fs::read_to_string(path) {
        Ok(source) => parse_and_verify_str(&source),
        Err(err) => ParsePrintReport {
            ok: false,
            functions: Vec::new(),
            errors: vec![format!("failed to read {}: {err}", path.display())],
        },
    }
}
