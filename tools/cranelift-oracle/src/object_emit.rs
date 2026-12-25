use crate::compile::build_isa;
use crate::{parse_clif_functions, strip_percent};
use cranelift_codegen::ir::{ExternalName, UserExternalName};
use cranelift_codegen::Context;
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use object::{Object, ObjectSection, ObjectSymbol};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct ObjectSectionSummary {
    pub name: String,
    pub size: u64,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ObjectSymbolSummary {
    pub name: String,
    pub kind: String,
    pub section: String,
    pub address: u64,
    pub size: u64,
    pub is_global: bool,
    pub is_definition: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmitObjectReport {
    pub ok: bool,
    pub target: String,
    pub binary_format: Option<String>,
    pub architecture: Option<String>,
    pub output_path: String,
    pub byte_size: usize,
    pub sections: Vec<ObjectSectionSummary>,
    pub symbols: Vec<ObjectSymbolSummary>,
    pub errors: Vec<String>,
}

/// Compile CLIF source into an ELF/COFF/Mach-O object file via `cranelift-object` and write it to `output_path`.
pub fn emit_object_from_str(
    source: &str,
    target: &str,
    opt_level: &str,
    output_path: &Path,
) -> EmitObjectReport {
    let out_str = output_path.display().to_string();
    let fail = |msg: String| EmitObjectReport {
        ok: false,
        target: target.to_string(),
        binary_format: None,
        architecture: None,
        output_path: out_str.clone(),
        byte_size: 0,
        sections: Vec::new(),
        symbols: Vec::new(),
        errors: vec![msg],
    };

    let isa = match build_isa(target, opt_level) {
        Ok(isa) => isa,
        Err(err) => return fail(err),
    };
    let triple_str = isa.triple().to_string();

    let mut funcs = match parse_clif_functions(source) {
        Ok(f) => f,
        Err(err) => return fail(format!("parse error: {err}")),
    };

    let obj_name = output_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("oracle.o");

    let builder = match ObjectBuilder::new(
        isa,
        obj_name,
        cranelift_module::default_libcall_names(),
    ) {
        Ok(b) => b,
        Err(err) => return fail(format!("ObjectBuilder error: {err}")),
    };
    let mut module = ObjectModule::new(builder);

    // First pass: declare all locally defined functions as Export so internal calls resolve.
    let mut func_ids: HashMap<String, FuncId> = HashMap::new();
    let mut ordered_decls: Vec<(FuncId, String)> = Vec::with_capacity(funcs.len());
    for func in &funcs {
        let raw_name = func.name.to_string();
        let sym_name = strip_percent(&raw_name).to_string();
        let fid = match module.declare_function(&sym_name, Linkage::Export, &func.signature) {
            Ok(id) => id,
            Err(err) => return fail(format!("declare_function({sym_name}) failed: {err}")),
        };
        func_ids.insert(sym_name.clone(), fid);
        ordered_decls.push((fid, sym_name));
    }

    // Second pass: rewrite TestCase external function references into module UserExternalNames,
    // then compile & define each function into the ObjectModule.
    for (mut func, (fid, sym_name)) in funcs.drain(..).zip(ordered_decls) {
        let ext_keys: Vec<_> = func.dfg.ext_funcs.keys().collect();
        for key in ext_keys {
            let (ext_name, sig_ref) = {
                let data = &func.dfg.ext_funcs[key];
                (data.name.clone(), data.signature)
            };
            if let ExternalName::TestCase(tc) = ext_name {
                let target_raw = tc.to_string();
                let target_sym = strip_percent(&target_raw).to_string();
                let callee_id = if let Some(&existing) = func_ids.get(&target_sym) {
                    existing
                } else {
                    let sig = func.dfg.signatures[sig_ref].clone();
                    match module.declare_function(&target_sym, Linkage::Import, &sig) {
                        Ok(id) => {
                            func_ids.insert(target_sym.clone(), id);
                            id
                        }
                        Err(err) => {
                            return fail(format!(
                                "declare imported function '{target_sym}' failed: {err}"
                            ));
                        }
                    }
                };
                let user_ref = func.declare_imported_user_function(UserExternalName {
                    namespace: 0,
                    index: callee_id.as_u32(),
                });
                func.dfg.ext_funcs[key].name = ExternalName::user(user_ref);
            }
        }

        let mut ctx = Context::for_function(func);
        if let Err(err) =
            module.define_function_with_control_plane(fid, &mut ctx, &mut Default::default())
        {
            return fail(format!("define_function({sym_name}) failed: {err}"));
        }
    }

    let product = module.finish();
    let bytes = match product.emit() {
        Ok(b) => b,
        Err(err) => return fail(format!("object emit failed: {err}")),
    };

    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(err) = fs::create_dir_all(parent) {
                return fail(format!(
                    "failed to create output dir {}: {err}",
                    parent.display()
                ));
            }
        }
    }

    if let Err(err) = fs::write(output_path, &bytes) {
        return fail(format!("failed to write {}: {err}", output_path.display()));
    }

    // Parse the emitted object bytes back with `object` to produce a ground-truth summary.
    let parsed = match object::File::parse(&*bytes) {
        Ok(p) => p,
        Err(err) => return fail(format!("failed to parse emitted object: {err}")),
    };

    let sections = parsed
        .sections()
        .map(|s| ObjectSectionSummary {
            name: s.name().unwrap_or("<non-utf8>").to_string(),
            size: s.size(),
            kind: format!("{:?}", s.kind()),
        })
        .collect();

    let symbols = parsed
        .symbols()
        .filter_map(|sym| {
            let name = sym.name().ok()?;
            if name.is_empty() {
                return None;
            }
            let section = match sym.section_index() {
                Some(idx) => parsed
                    .section_by_index(idx)
                    .ok()
                    .and_then(|s| s.name().ok())
                    .unwrap_or("<unknown>")
                    .to_string(),
                None => format!("{:?}", sym.section()),
            };
            Some(ObjectSymbolSummary {
                name: name.to_string(),
                kind: format!("{:?}", sym.kind()),
                section,
                address: sym.address(),
                size: sym.size(),
                is_global: sym.is_global(),
                is_definition: sym.is_definition(),
            })
        })
        .collect();

    EmitObjectReport {
        ok: true,
        target: triple_str,
        binary_format: Some(format!("{:?}", parsed.format())),
        architecture: Some(format!("{:?}", parsed.architecture())),
        output_path: out_str,
        byte_size: bytes.len(),
        sections,
        symbols,
        errors: Vec::new(),
    }
}

/// Compile a `.clif` file on disk into an object file.
pub fn emit_object_from_file(
    input_path: &Path,
    target: &str,
    opt_level: &str,
    output_path: &Path,
) -> EmitObjectReport {
    match fs::read_to_string(input_path) {
        Ok(source) => emit_object_from_str(&source, target, opt_level, output_path),
        Err(err) => EmitObjectReport {
            ok: false,
            target: target.to_string(),
            binary_format: None,
            architecture: None,
            output_path: output_path.display().to_string(),
            byte_size: 0,
            sections: Vec::new(),
            symbols: Vec::new(),
            errors: vec![format!("failed to read {}: {err}", input_path.display())],
        },
    }
}
