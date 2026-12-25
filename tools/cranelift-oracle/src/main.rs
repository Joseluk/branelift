use anyhow::Result;
use clap::{Parser, Subcommand};
use cranelift_oracle::{compile, corpus, interpret, object_emit, parse, x64_suite};
use std::path::PathBuf;

/// Rust Cranelift parity oracle producing machine-readable JSON ground truth for Branelift.
#[derive(Parser, Debug)]
#[command(name = "cranelift-oracle", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Parse CLIF using cranelift_reader and verify with cranelift_codegen.
    ParsePrint {
        /// Path to the input .clif file.
        file: PathBuf,
    },
    /// Interpret CLIF functions via cranelift_interpreter (explicit --fn/--args or ; run: directives).
    Interpret {
        /// Path to the input .clif file.
        file: PathBuf,
        /// Optional function name to invoke directly.
        #[arg(long = "fn")]
        fn_name: Option<String>,
        /// Optional comma-separated typed arguments, e.g. "i64:10,i64:20".
        #[arg(long)]
        args: Option<String>,
    },
    /// Compile CLIF functions with Cranelift ISA + Context::compile.
    Compile {
        /// Path to the input .clif file.
        file: PathBuf,
        /// Target architecture alias (x86_64, aarch64) or full target triple.
        #[arg(long, default_value = "x86_64")]
        target: String,
        /// Optimization level: none, speed, or speed_and_size.
        #[arg(long, default_value = "speed")]
        opt: String,
    },
    /// Emit a native ELF/COFF/Mach-O object file via cranelift-object.
    EmitObject {
        /// Path to the input .clif file.
        file: PathBuf,
        /// Full target triple (e.g. x86_64-unknown-linux-gnu, x86_64-pc-windows-msvc, aarch64-apple-darwin).
        #[arg(long)]
        target: String,
        /// Optimization level: none, speed, or speed_and_size.
        #[arg(long, default_value = "speed")]
        opt: String,
        /// Output object file path.
        #[arg(short = 'o', long = "output")]
        output: PathBuf,
    },
    /// Output JSON test vectors of real Cranelift x86-64 compiled functions.
    X64EncodeSuite {
        /// Optimization level: none, speed, or speed_and_size.
        #[arg(long, default_value = "speed")]
        opt: String,
    },
    /// Run all .clif files in a directory through parse + verify + interpret + compile.
    CorpusRun {
        /// Directory containing .clif files.
        dir: PathBuf,
        /// Target architecture alias (x86_64, aarch64) or full target triple.
        #[arg(long, default_value = "x86_64")]
        target: String,
        /// Optimization level: none, speed, or speed_and_size.
        #[arg(long, default_value = "speed")]
        opt: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let json = match cli.command {
        Commands::ParsePrint { file } => {
            let report = parse::parse_and_verify_file(&file);
            serde_json::to_string_pretty(&report)?
        }
        Commands::Interpret {
            file,
            fn_name,
            args,
        } => {
            let report = interpret::interpret_file(&file, fn_name.as_deref(), args.as_deref());
            serde_json::to_string_pretty(&report)?
        }
        Commands::Compile { file, target, opt } => {
            let report = compile::compile_file(&file, &target, &opt);
            serde_json::to_string_pretty(&report)?
        }
        Commands::EmitObject {
            file,
            target,
            opt,
            output,
        } => {
            let report = object_emit::emit_object_from_file(&file, &target, &opt, &output);
            serde_json::to_string_pretty(&report)?
        }
        Commands::X64EncodeSuite { opt } => {
            let report = x64_suite::run_x64_encode_suite(&opt);
            serde_json::to_string_pretty(&report)?
        }
        Commands::CorpusRun { dir, target, opt } => {
            let report = corpus::run_corpus(&dir, &target, &opt);
            serde_json::to_string_pretty(&report)?
        }
    };

    println!("{json}");
    Ok(())
}
