use crate::{bytes_to_hex, parse_clif_functions};
use cranelift_codegen::isa::{self, OwnedTargetIsa};
use cranelift_codegen::print_errors::pretty_error;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::Context;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::str::FromStr;
use target_lexicon::Triple;

#[derive(Debug, Clone, Serialize)]
pub struct RelocInfo {
    pub offset: u32,
    pub kind: String,
    pub target: String,
    pub addend: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrapInfo {
    pub offset: u32,
    pub code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StackSlotInfo {
    pub slot: String,
    pub size: u32,
    pub align_shift: u8,
    pub frame_offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StackFrameInfo {
    pub frame_to_fp_offset: Option<u32>,
    pub num_sized_stack_slots: usize,
    pub stack_slots: Vec<StackSlotInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompiledFunctionInfo {
    pub name: String,
    pub code_hex: String,
    pub code_len: usize,
    pub total_size: u32,
    pub reloc_count: usize,
    pub relocs: Vec<RelocInfo>,
    pub trap_count: usize,
    pub traps: Vec<TrapInfo>,
    pub stack_frame: StackFrameInfo,
    pub disassembly: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompileReport {
    pub ok: bool,
    pub target: String,
    pub opt_level: String,
    pub functions: Vec<CompiledFunctionInfo>,
    pub errors: Vec<String>,
}

/// Resolve short target aliases (`x86_64`, `aarch64`) or full target triples.
pub fn resolve_triple(target: &str) -> Result<Triple, String> {
    let canonical = match target {
        "x86_64" | "x64" => "x86_64-unknown-linux-gnu",
        "aarch64" | "arm64" => "aarch64-unknown-linux-gnu",
        other => other,
    };
    Triple::from_str(canonical).map_err(|e| format!("invalid target triple '{target}': {e}"))
}

/// Build a Cranelift `TargetIsa` for the given target and optimization level.
pub fn build_isa(target: &str, opt_level: &str) -> Result<OwnedTargetIsa, String> {
    let triple = resolve_triple(target)?;
    let mut flag_builder = settings::builder();
    flag_builder
        .set("opt_level", opt_level)
        .map_err(|e| format!("invalid opt_level '{opt_level}': {e}"))?;
    flag_builder
        .set("enable_verifier", "true")
        .map_err(|e| format!("failed to set enable_verifier: {e}"))?;
    let flags = settings::Flags::new(flag_builder);
    let isa_builder =
        isa::lookup(triple).map_err(|e| format!("unsupported target '{target}': {e}"))?;
    isa_builder
        .finish(flags)
        .map_err(|e| format!("failed to create ISA for '{target}': {e}"))
}

/// Compile a single Cranelift IR `Function` with the given ISA and capture full diagnostics.
pub fn compile_single_function(
    func: cranelift_codegen::ir::Function,
    isa: &dyn isa::TargetIsa,
) -> Result<CompiledFunctionInfo, String> {
    let name = func.name.to_string();
    let mut ctx = Context::for_function(func);
    ctx.set_disasm(true);

    ctx.compile(isa, &mut Default::default())
        .map_err(|err| format!("{name}: {}", pretty_error(err.func, err.inner)))?;
    let compiled = ctx
        .compiled_code()
        .ok_or_else(|| format!("{name}: missing compiled code after compile"))?;

    let code_bytes = compiled.code_buffer();
    let code_hex = bytes_to_hex(code_bytes);
    let code_len = code_bytes.len();
    let total_size = compiled.code_info().total_size;

    let relocs: Vec<RelocInfo> = compiled
        .buffer
        .relocs()
        .iter()
        .map(|r| RelocInfo {
            offset: r.offset,
            kind: r.kind.to_string(),
            target: r.target.display(Some(&ctx.func.params)).to_string(),
            addend: r.addend,
        })
        .collect();

    let traps: Vec<TrapInfo> = compiled
        .buffer
        .traps()
        .iter()
        .map(|t| TrapInfo {
            offset: t.offset,
            code: t.code.to_string(),
        })
        .collect();

    let frame_layout = compiled.buffer.frame_layout();
    let frame_to_fp_offset = frame_layout.map(|fl| fl.frame_to_fp_offset);
    let stack_slots: Vec<StackSlotInfo> = ctx
        .func
        .sized_stack_slots
        .iter()
        .map(|(ss, data)| {
            let frame_offset = frame_layout.and_then(|fl| fl.stackslots.get(ss).map(|s| s.offset));
            StackSlotInfo {
                slot: ss.to_string(),
                size: data.size,
                align_shift: data.align_shift,
                frame_offset,
            }
        })
        .collect();

    let stack_frame = StackFrameInfo {
        frame_to_fp_offset,
        num_sized_stack_slots: stack_slots.len(),
        stack_slots,
    };

    Ok(CompiledFunctionInfo {
        name,
        code_hex,
        code_len,
        total_size,
        reloc_count: relocs.len(),
        relocs,
        trap_count: traps.len(),
        traps,
        stack_frame,
        disassembly: compiled.vcode.clone(),
    })
}

/// Compile all CLIF functions in a source string for the given target and optimization level.
pub fn compile_str(source: &str, target: &str, opt_level: &str) -> CompileReport {
    let isa = match build_isa(target, opt_level) {
        Ok(isa) => isa,
        Err(err) => {
            return CompileReport {
                ok: false,
                target: target.to_string(),
                opt_level: opt_level.to_string(),
                functions: Vec::new(),
                errors: vec![err],
            };
        }
    };

    let triple_str = isa.triple().to_string();
    let funcs = match parse_clif_functions(source) {
        Ok(funcs) => funcs,
        Err(err) => {
            return CompileReport {
                ok: false,
                target: triple_str,
                opt_level: opt_level.to_string(),
                functions: Vec::new(),
                errors: vec![format!("parse error: {err}")],
            };
        }
    };

    let mut compiled_funcs = Vec::with_capacity(funcs.len());
    let mut errors = Vec::new();

    for func in funcs {
        match compile_single_function(func, &*isa) {
            Ok(info) => compiled_funcs.push(info),
            Err(err) => errors.push(err),
        }
    }

    CompileReport {
        ok: errors.is_empty(),
        target: triple_str,
        opt_level: opt_level.to_string(),
        functions: compiled_funcs,
        errors,
    }
}

/// Compile a `.clif` file on disk.
pub fn compile_file(path: &Path, target: &str, opt_level: &str) -> CompileReport {
    match fs::read_to_string(path) {
        Ok(source) => compile_str(&source, target, opt_level),
        Err(err) => CompileReport {
            ok: false,
            target: target.to_string(),
            opt_level: opt_level.to_string(),
            functions: Vec::new(),
            errors: vec![format!("failed to read {}: {err}", path.display())],
        },
    }
}
