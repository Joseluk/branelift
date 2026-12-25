pub mod compile;
pub mod corpus;
pub mod interpret;
pub mod object_emit;
pub mod parse;
pub mod x64_suite;

use cranelift_codegen::ir::Function;
use cranelift_reader::{parse_functions, parse_test, ParseOptions};

/// Format raw bytes as lowercase hexadecimal.
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Detect whether CLIF source contains Cranelift filetest directives (`test `, `set `, `target `).
pub fn has_filetest_header(source: &str) -> bool {
    source.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("test ")
            || trimmed.starts_with("set ")
            || trimmed.starts_with("target ")
    })
}

/// Parse all CLIF functions from source, using `cranelift_reader::parse_functions` for plain CLIF
/// and falling back to `cranelift_reader::parse_test` when filetest headers are present.
pub fn parse_clif_functions(source: &str) -> Result<Vec<Function>, String> {
    if has_filetest_header(source) {
        let test_file =
            parse_test(source, ParseOptions::default()).map_err(|e| e.to_string())?;
        Ok(test_file.functions.into_iter().map(|(f, _)| f).collect())
    } else {
        parse_functions(source).map_err(|e| e.to_string())
    }
}

/// Strip an optional leading `%` from a CLIF function name.
pub fn strip_percent(name: &str) -> &str {
    name.strip_prefix('%').unwrap_or(name)
}
