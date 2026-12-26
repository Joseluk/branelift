# Contributing to Branelift

Issues and pull requests are welcome. For a large change, please open an issue first. Everyone here follows the
[code of conduct](CODE_OF_CONDUCT.md), and security problems go in [a private report](SECURITY.md).

## Build and test

You need [Blood 0.0.23](https://github.com/anomalyco/blood#get-started) or later.

```sh
blood test --release      # while you work
blood check && blood lint # before you commit
```

On Linux, Blood links with Clang 16 or later: `sudo apt install clang lld` on Debian and Ubuntu. On Windows it needs
Clang and the Visual Studio Build Tools, as [its guide](https://github.com/anomalyco/blood/blob/HEAD/docs/windows-bootstrap.md#install-it) says.

## Follow Cranelift

Branelift must match [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift) (`0.139.1`) in
semantics: parsed IR, verifier diagnostics, trap behavior, optimized results, and executed native machine code must
agree bit for bit.

With Rust and Python 3 installed, `tools/parity.sh` builds both `branelift-cli` and `tools/cranelift-oracle` and checks
every fixture in `tools/cranelift-oracle/fixtures/`:

```sh
sh tools/parity.sh
```

When adding or fixing an instruction, lowering rule, or verifier check, add a `.clif` test case with `; run:` directives
under `tools/cranelift-oracle/fixtures/` (or an `invalid_*.clif` file for verifier rejections) and verify it with
`sh tools/parity.sh`.

## Architecture boundary

Keep the compiler core pure Blood (`caps: []`, zero C dependencies). OS executable memory and `@indirect` native calls
belong strictly inside `pkg/branelift-jit-mem/`, and C11 `@export` shims belong inside `pkg/branelift-capi/`.

## Guidelines

- Write code, comments, commits, and documentation in English.
- Follow the [Blood style guide](https://github.com/anomalyco/blood/blob/HEAD/docs/blood-style.md).
- Keep `blood check`, `blood lint` (0 findings), and `blood test --release` (0 warnings) clean.
- Add a test for each behavior you add or fix.
- When you port code or tests from Cranelift, say where they come from.

By contributing, you agree to license your work under the [MIT License](LICENSE).
