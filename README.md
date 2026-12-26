<p align="center">
  <img src="assets/cover.svg" width="830" alt="Branelift, a red origami crane with drops of blood">
</p>

<p align="center">
  <b>A native code generator written in Blood, ported from Cranelift.</b><br>
  x86-64 and AArch64, JIT and AOT, from one pure-Blood core.
</p>

<p align="center">
  <a href="https://github.com/Joseluk/branelift/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Joseluk/branelift/ci.yml?branch=main&style=flat-square&label=ci"></a>
  <a href="https://github.com/Joseluk/branelift/releases"><img alt="Latest version" src="https://img.shields.io/github/v/tag/Joseluk/branelift?filter=v*&style=flat-square&color=dc1f3a&label=version"></a>
  <a href="https://github.com/anomalyco/blood"><img alt="Blood 0.0.23 or later" src="https://img.shields.io/badge/blood-0.0.23%2B-dc1f3a?style=flat-square"></a>
  <a href="#the-same-bits"><img alt="Parity with Cranelift 0.139.1" src="https://img.shields.io/badge/parity-Cranelift%200.139.1-dc1f3a?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
  <br>
  <a href="#what-is-in-it"><img alt="x86-64 and AArch64 targets" src="https://img.shields.io/badge/targets-x86--64%20%7C%20AArch64-dc1f3a?style=flat-square"></a>
  <a href="#what-is-in-it"><img alt="JIT, ELF64, COFF, and Mach-O outputs" src="https://img.shields.io/badge/outputs-JIT%20%7C%20ELF64%20%7C%20COFF%20%7C%20Mach--O-dc1f3a?style=flat-square"></a>
  <a href="#prebuilt-releases"><img alt="Linux, Windows, macOS, iOS, Android, and WebAssembly" src="https://img.shields.io/badge/runs%20on-Linux%20%7C%20Windows%20%7C%20macOS%20%7C%20iOS%20%7C%20Android%20%7C%20Wasm-dc1f3a?style=flat-square"></a>
</p>

Branelift is a port of [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift) from Rust to
[Blood](https://github.com/anomalyco/blood). It parses, verifies, optimizes, and compiles Cranelift IR (CLIF) to native
x86-64 and AArch64 machine code for both live JIT execution and linkable AOT object files. The compiler core is pure
Blood (`caps: []`, zero C dependencies); OS executable memory and `@indirect` native calls live only in
`branelift-jit-mem` behind `linear` handles and strict W^X page transitions.

<p align="center">
  <img src="assets/pipeline.svg" width="830" alt="Branelift compilation pipeline: CLIF parser, SSA FunctionBuilder, and ISLE compiler feed the pure-Blood IR, verifier, e-graph optimizer, Ion register allocator, and x86-64/AArch64 backends, producing live W^X JIT code, pure-Blood ELF64/COFF/Mach-O 64 object files, a C11 ABI library, and a CLI across Linux, Windows, macOS, iOS, Android, and WebAssembly.">
</p>

## The same bits

Every layer is verified against upstream Cranelift `0.139.1`. On every push and pull request, CI builds both
`branelift-cli` and `tools/cranelift-oracle` and runs the corpus through both compilers, checking parsed IR, verifier
rejections, pre-optimization and post-optimization `; run:` values and traps, x86-64 and AArch64 compilation, and live
native x86-64 CPU execution bit for bit.

<p align="center">
  <img src="assets/parity.svg" width="830" alt="Branelift against Cranelift 0.139.1: 7/7 valid CLIF fixtures (44 functions), 4/4 verifier negative tests caught, 110/110 pre-opt run checks, 110/110 post-opt run checks at OptLevel.Speed, 14/14 x86-64 and AArch64 compilations, 55/55 live x86-64 CPU runs, 50/50 fuzzgen JIT differential runs, and 265/265 workspace tests with 0 lint findings.">
</p>

## What is in it

- **Frontends & IR:** full CLIF types, entities, DFG, layout, flags, `.clif` parser and printer, Braun et al. SSA
  `FunctionBuilder` with trivial-phi elimination and `Switch` lowering, and the ISLE term-rewriting compiler generating
  Blood.
- **Verification & optimization:** full IR verifier, CFG with Graphviz DOT output, Cooper–Harvey–Kennedy dominator
  tree, natural loop analysis, unreachable/dead-code cleanup, constant branch folding, and dominator-scoped e-graph/GVN
  passes.
- **Register allocation & backends:** ISA-agnostic SSA liveness, Ion register allocator, parallel-move cycle resolver,
  and symbolic allocation checker; x86-64 assembler and backend (System V AMD64 and Windows Fastcall); AArch64 assembler
  and backend (AAPCS64 and Apple Silicon); plus host target auto-detection.
- **JIT, AOT & C11 ABI:** multi-function `JitModule` with W^X staging, `CallRel32`/data relocations, and `linear`
  `FinalizedJit` handles; pure-Blood ELF64, PE/COFF, and Mach-O 64 object writer and `ObjectModule`; nine `@export` C11
  entry points with an auto-generated `branelift.h`; and a `clif-util`-style CLI.
- **Testing & fuzzing:** CLIF reference interpreter, filetest runner (`verifier`, `interpret`, `optimize`, `cat`,
  `print-cfg`), and deterministic random valid-IR generator (`branelift-fuzzgen`).

Not here yet: vector SIMD IR lowering beyond the raw x86-64 and AArch64 encoders, RISC-V and s390x backends, DWARF
unwind tables, and a live ARM64 JIT invoker. The API may still change.

## Getting started

You need [Blood 0.0.23](https://github.com/anomalyco/blood#get-started) or later. On Windows, install Clang and the
Visual Studio Build Tools as [Blood's guide](https://github.com/anomalyco/blood/blob/HEAD/docs/windows-bootstrap.md#install-it)
explains.

```sh
git clone https://github.com/Joseluk/branelift && cd branelift
blood check && blood lint
blood test --release
sh tools/parity.sh
```

### From Blood

This builds `add(a: i64, b: i64) -> i64` in SSA form, compiles it to native x86-64 machine code at `OptLevel.Speed`,
flips the page to read-execute, calls it directly on the CPU, and frees the linear region on exit:

```blood
pub fn jit_add(a: i64, b: i64) -> i64 fails { branelift_jit.JitError } {
    provide { std.Unsafe } {
    provide { branelift_jit_mem.JitSys } {
        let flags = branelift_ir.Flags.default().with_opt_level(.Speed)
        let m = branelift_jit.JitModule.new(flags)

        let sig = branelift_ir.Signature.new(.Fast)
        sig.params.push(branelift_ir.AbiParam.new(branelift_ir.I64))
        sig.params.push(branelift_ir.AbiParam.new(branelift_ir.I64))
        sig.returns.push(branelift_ir.AbiParam.new(branelift_ir.I64))

        let id = m.declare_function("add", .Export, sig.clone())?
        let func = branelift_ir.Function.with_name_signature(
            branelift_ir.ExternalName.testcase("add"),
            move sig,
        )
        let b = branelift_frontend.FunctionBuilder.new(move func)
        let entry = b.create_block()
        b.append_block_params_for_function_params(entry)
        b.switch_to_block(entry)
        b.seal_block(entry)
        let ps = b.block_params(entry).to_vec()
        let sum = b.ins_iadd(ps[0], ps[1])
        let _ = b.ins_return([sum])
        m.define_function(id, b.finalize())?

        let jit = m.finalize_definitions()?
        defer branelift_jit.FinalizedJit.free(move jit)
        jit.call_2_i64("add", a, b)?
    }
    }
}
```

Blood denies raw OS memory to remote fetched packages, so include Branelift in your workspace (for example via a git
submodule under `vendor/branelift`) when using `branelift-jit`. For pure AOT compilation with `branelift-object`,
no `Unsafe` or OS capabilities are required.

### From the CLI

```sh
blood build branelift_cli.main --release -o branelift
./branelift test tools/cranelift-oracle/fixtures/04_control_flow.clif
./branelift run tools/cranelift-oracle/fixtures/04_control_flow.clif --fn fib --args 10
./branelift emit-obj tools/cranelift-oracle/fixtures/04_control_flow.clif \
    --target x86_64-unknown-linux-gnu -o fib.o
```

On Windows, pass `-o branelift.exe`.

### From C, Swift, Kotlin, or WebAssembly

`branelift-capi` exports nine zero-dependency C11 functions with a uniform `i32` return contract (`>= 0` bytes written,
negative error codes on invalid UTF-8, parse, verify, codegen, target, buffer, or interpreter failures):

```c
#include "branelift.h"

const uint8_t clif[] =
    "function %add(i64, i64) -> i64 {\n"
    "block0(v0: i64, v1: i64):\n"
    "    v2 = iadd v0, v1\n"
    "    return v2\n"
    "}\n";
const uint8_t triple[] = "aarch64-apple-darwin";
uint8_t obj[4096];

int32_t n = branelift_emit_object(
    clif, sizeof(clif) - 1,
    triple, sizeof(triple) - 1,
    1, /* OptLevel.Speed */
    obj, sizeof(obj)
);
```

## Prebuilt releases

Every tag publishes verified archives and `SHA256SUMS.txt` on
[GitHub Releases](https://github.com/Joseluk/branelift/releases):

| Platform | Archive | Contents |
|---|---|---|
| Linux x86-64 | `branelift-v*-linux-x86_64.tar.gz` | `bin/branelift`, `lib/libbranelift.{so,a}`, `include/branelift.h` |
| Linux ARM64 | `branelift-v*-linux-aarch64.tar.gz` | `bin/branelift`, `lib/libbranelift.{so,a}`, `include/branelift.h` |
| Windows x64 | `branelift-v*-windows-x86_64.zip` | `bin/branelift.exe`, `lib/branelift.{dll,lib}`, `include/branelift.h` |
| macOS Apple Silicon | `branelift-v*-macos-arm64.tar.gz` | `bin/branelift`, `lib/libbranelift.{dylib,a}`, `include/branelift.h` |
| iOS, iPadOS & Catalyst | `branelift-v*-ios-xcframework.zip` | `Branelift.xcframework` (`ios-arm64`, `ios-sim-arm64`, `maccatalyst-arm64`) |
| Android (API 28+) | `branelift-v*-android-arm64-v8a.zip` | `jniLibs/arm64-v8a/libbranelift.so`, `bin/branelift`, `include/branelift.h` |
| WebAssembly | `branelift-v*-wasm32.zip` | `lib/branelift.wasm`, `include/branelift.h` |

## Packages

- **Foundations & ISLE:** [`branelift-entity`](pkg/branelift-entity/) (maps, sets, list pools, sparse maps, packed
  options), [`branelift-bitset`](pkg/branelift-bitset/) (scalar, compound, and inline-128 hybrid bitsets),
  [`branelift-bforest`](pkg/branelift-bforest/) (arena B+-tree forests),
  [`branelift-control`](pkg/branelift-control/) (deterministic chaos control plane), and
  [`branelift-isle`](pkg/branelift-isle/) (ISLE compiler generating Blood).
- **IR, frontend & mid-end:** [`branelift-ir`](pkg/branelift-ir/) (CLIF types, opcodes, DFG, layout, settings, printer),
  [`branelift-reader`](pkg/branelift-reader/) (`.clif` parser and `; run:` directives),
  [`branelift-frontend`](pkg/branelift-frontend/) (Braun SSA builder and `Switch` lowering),
  [`branelift-opt`](pkg/branelift-opt/) (IR verifier, CFG/DOT, domtree, loops, e-graph/GVN optimizer),
  [`branelift-interpreter`](pkg/branelift-interpreter/) (CLIF reference interpreter),
  [`branelift-filetests`](pkg/branelift-filetests/) (filetest runner), and
  [`branelift-fuzzgen`](pkg/branelift-fuzzgen/) (seeded random valid-IR generator).
- **Register allocation & backends:** [`branelift-regalloc`](pkg/branelift-regalloc/) (liveness, Ion allocator,
  parallel-move resolver, symbolic checker), [`branelift-x64-asm`](pkg/branelift-x64-asm/) and
  [`branelift-codegen-x64`](pkg/branelift-codegen-x64/) (x86-64 assembler and backend),
  [`branelift-aarch64-asm`](pkg/branelift-aarch64-asm/) and
  [`branelift-codegen-aarch64`](pkg/branelift-codegen-aarch64/) (AArch64 assembler and backend),
  [`branelift-codegen`](pkg/branelift-codegen/) (unified `Context` and `TargetIsa`), and
  [`branelift-native`](pkg/branelift-native/) (host triple and CPU feature detection).
- **Modules, JIT, AOT, C ABI & CLI:** [`branelift-module`](pkg/branelift-module/) (declarations, linkage, data
  descriptions), [`branelift-objfmt`](pkg/branelift-objfmt/) (pure-Blood ELF64, PE/COFF, and Mach-O 64 writer),
  [`branelift-object`](pkg/branelift-object/) (`ObjectModule` AOT emitter),
  [`branelift-jit-mem`](pkg/branelift-jit-mem/) (isolated W^X executable memory and `@indirect` caller),
  [`branelift-jit`](pkg/branelift-jit/) (multi-function `JitModule` and `linear` `FinalizedJit`),
  [`branelift-capi`](pkg/branelift-capi/) (C11 ABI library), and
  [`branelift-cli`](pkg/branelift-cli/) (command-line driver).

## Contributing

Bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems
[privately](SECURITY.md).

[MIT](LICENSE). Branelift builds on the work of the
[Cranelift and Wasmtime contributors](https://github.com/bytecodealliance/wasmtime); see the
[third-party notices](THIRD-PARTY-NOTICES.md).
