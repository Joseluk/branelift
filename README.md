<p align="center">
  <img src="assets/cover.svg" width="830" alt="Branelift, a red origami crane with drops of blood">
</p>

<p align="center">
  <b>A native code generator for compilers and virtual machines, written in Blood.</b>
</p>

<p align="center">
  <a href="https://github.com/Joseluk/branelift/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Joseluk/branelift/ci.yml?branch=main&style=flat-square&label=ci"></a>
  <a href="https://github.com/anomalyco/blood"><img alt="Blood 0.0.23+" src="https://img.shields.io/badge/blood-0.0.23%2B-dc1f3a?style=flat-square"></a>
  <a href="#parity-with-cranelift"><img alt="Parity with Cranelift 0.139.1" src="https://img.shields.io/badge/parity-Cranelift%200.139.1-dc1f3a?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
</p>

Branelift is a port of [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift) from Rust to
[Blood](https://github.com/anomalyco/blood). It compiles Cranelift intermediate representation (CLIF) into native
machine code for **x86-64** and **AArch64**, supporting both **just-in-time (JIT)** execution and **ahead-of-time
(AOT)** relocatable object emission (**ELF64**, **PE/COFF**, and **Mach-O 64**).

The compiler core is pure Blood (`caps: []`, zero C dependencies). OS executable memory and `@indirect` native calls
are isolated inside `branelift-jit-mem` and `branelift-jit`, with `linear` memory handles and strict W^X page
transitions.

## What is implemented

- **Foundations & ISLE:** entity maps/sets/pools (`branelift-entity`), scalar/compound/hybrid bitsets (`branelift-bitset`),
  arena B+-tree forests (`branelift-bforest`), deterministic chaos control plane (`branelift-control`), and the ISLE
  term-rewriting compiler targeting Blood (`branelift-isle`).
- **IR, frontend, parser & reference interpreter:** full CLIF types, entities, opcodes, DFG, doubly-linked layout,
  settings, and CLIF text printer (`branelift-ir`); `.clif` parser & `; run:` directive reader (`branelift-reader`);
  Braun et al. SSA construction frontend with trivial-phi elimination and `Switch` lowering (`branelift-frontend`);
  CLIF reference interpreter (`branelift-interpreter`); filetest runner (`branelift-filetests`); and deterministic
  random valid-IR generator (`branelift-fuzzgen`).
- **Verification & optimization:** full IR verifier, CFG + Graphviz DOT printer, Cooper–Harvey–Kennedy dominator tree,
  natural loop analysis, unreachable-code and dead-code elimination, constant branch/phi folding, and dominator-scoped
  e-graph/GVN/peephole optimization (`branelift-opt`).
- **Register allocation & native backends:** ISA-agnostic SSA liveness, Ion/FastAlloc register allocator, parallel-move
  cycle resolver, and symbolic allocation checker (`branelift-regalloc`); x86-64 assembler (`branelift-x64-asm`) and
  x86-64 backend supporting Windows Fastcall and System V AMD64 (`branelift-codegen-x64`); AArch64 assembler
  (`branelift-aarch64-asm`) and AAPCS64/Apple AArch64 backend (`branelift-codegen-aarch64`); unified `Context` and
  `TargetIsa` facade (`branelift-codegen`); and host target auto-detection (`branelift-native`).
- **JIT, AOT & CLI:** module declarations and linkage (`branelift-module`), pure-Blood ELF64/COFF/Mach-O 64 object
  writer (`branelift-objfmt`), AOT object module (`branelift-object`), W^X executable memory (`branelift-jit-mem`),
  multi-function JIT module with live `CallRel32`/data relocation patching (`branelift-jit`), and a `clif-util`-style
  CLI (`branelift-cli`).

## Parity with Cranelift

`tools/parity.sh` builds both `branelift-cli` and `tools/cranelift-oracle` (linked against upstream Cranelift `0.139.1`)
and compares them across the `.clif` fixture corpus:

- **7/7** valid fixtures and **44/44** functions parsed and verified identically.
- **4/4** invalid verifier fixtures rejected identically.
- **110/110** pre-optimization and **110/110** post-optimization `; run:` value and trap checks matched bit-for-bit.
- **7/7** x86-64 and **7/7** AArch64 compilation fixtures compiled cleanly on both compilers.
- **55/55** eligible functions executed natively on the host x86-64 CPU matching Cranelift's interpreter bit-for-bit,
  plus **50/50** randomly generated `branelift-fuzzgen` SSA functions verified CPU-vs-interpreter in `branelift-jit`.

## Getting started

You need [Blood 0.0.23](https://github.com/anomalyco/blood) or later:

```sh
blood check
blood lint
blood test --release
sh tools/parity.sh
```

Build and run the CLI:

```sh
blood build branelift_cli.main --release -o branelift
./branelift test tools/cranelift-oracle/fixtures/04_control_flow.clif
./branelift run tools/cranelift-oracle/fixtures/04_control_flow.clif --fn fib --args 10
./branelift emit-obj tools/cranelift-oracle/fixtures/04_control_flow.clif --target x86_64-unknown-linux-gnu -o fib.o
```

## Packages

| Package | Role |
|---|---|
| [`branelift-control`](pkg/branelift-control/) | Deterministic chaos-mode `ControlPlane` for compiler fuzzing |
| [`branelift-entity`](pkg/branelift-entity/) | `PrimaryMap`, `SecondaryMap`, `EntitySet`, `ListPool`/`EntityList`, `SparseMap`, `PackedOption` |
| [`branelift-bitset`](pkg/branelift-bitset/) | `ScalarBitSet*`, `CompoundBitSet`, and inline-128 `HybridBitSet` |
| [`branelift-bforest`](pkg/branelift-bforest/) | Arena-backed B+-tree `MapForest` and `SetForest` |
| [`branelift-isle`](pkg/branelift-isle/) | ISLE term-rewriting compiler generating Blood 0.0.23 |
| [`branelift-ir`](pkg/branelift-ir/) | CLIF types, entities, opcodes, DFG, layout, `Function`, flags, and text printer |
| [`branelift-reader`](pkg/branelift-reader/) | `.clif` parser and `; run:` filetest directive parser |
| [`branelift-frontend`](pkg/branelift-frontend/) | Braun et al. SSA builder, `FunctionBuilder`, and `Switch` lowering |
| [`branelift-interpreter`](pkg/branelift-interpreter/) | CLIF reference interpreter for all core opcodes, memory, calls, and traps |
| [`branelift-opt`](pkg/branelift-opt/) | IR verifier, CFG/DOT, Cooper–Harvey–Kennedy domtree, loops, and e-graph/GVN optimizer |
| [`branelift-filetests`](pkg/branelift-filetests/) | Filetest runner (`verifier`, `interpret`, `optimize`, `cat`, `print-cfg`) |
| [`branelift-fuzzgen`](pkg/branelift-fuzzgen/) | Deterministic random valid CLIF generator for differential testing |
| [`branelift-regalloc`](pkg/branelift-regalloc/) | SSA liveness, Ion/FastAlloc register allocator, parallel-move resolver, and symbolic checker |
| [`branelift-x64-asm`](pkg/branelift-x64-asm/) | x86-64 machine-code encoder (GP, SSE2/SSE4.1, SIMD, labels, relocations) |
| [`branelift-aarch64-asm`](pkg/branelift-aarch64-asm/) | AArch64 (ARMv8-A) and NEON instruction encoder |
| [`branelift-codegen-x64`](pkg/branelift-codegen-x64/) | x86-64 backend (Windows Fastcall & System V AMD64) |
| [`branelift-codegen-aarch64`](pkg/branelift-codegen-aarch64/) | AArch64 backend (AAPCS64 & Apple AArch64) |
| [`branelift-codegen`](pkg/branelift-codegen/) | Unified `Context` and `TargetIsa` compilation facade |
| [`branelift-native`](pkg/branelift-native/) | Host target triple, ABI, and CPU feature auto-detection |
| [`branelift-module`](pkg/branelift-module/) | Multi-function/data declarations, linkage rules, and `DataDescription` |
| [`branelift-objfmt`](pkg/branelift-objfmt/) | Pure-Blood ELF64, PE/COFF, and Mach-O 64 relocatable object writer |
| [`branelift-object`](pkg/branelift-object/) | AOT `ObjectModule` emitting linkable `.o`/`.obj` files |
| [`branelift-jit-mem`](pkg/branelift-jit-mem/) | Isolated W^X executable memory and `@indirect` native invoker |
| [`branelift-jit`](pkg/branelift-jit/) | Multi-function `JitModule` with live relocation patching and `linear` `FinalizedJit` |
| [`branelift-capi`](pkg/branelift-capi/) | C11 ABI library (`@export` + `branelift.h`) for Desktop, iOS, Android, and WebAssembly |
| [`branelift-cli`](pkg/branelift-cli/) | Command-line driver (`verify`, `cat`, `opt`, `interpret`, `test`, `compile`, `run`, `emit-obj`, `isle`, `parity-corpus`) |

## Releases (Desktop, Mobile & WebAssembly)

Prebuilt release archives are published on [GitHub Releases](https://github.com/Joseluk/branelift/releases) with
`SHA256SUMS.txt` for:

- **Linux:** `x86_64` and `aarch64` (`bin/branelift`, `lib/libbranelift.{so,a}`, `include/branelift.h`)
- **Windows:** `x86_64` (`bin/branelift.exe`, `lib/branelift.{dll,lib}`, `include/branelift.h`)
- **macOS:** Apple Silicon (`arm64`) and Intel (`x86_64`) (`bin/branelift`, `lib/libbranelift.{dylib,a}`, `include/branelift.h`)
- **iOS / iPadOS / Mac Catalyst:** `Branelift.xcframework` (`ios-arm64`, `ios-sim-arm64`, `maccatalyst-arm64` + `module.modulemap`)
- **Android (API 28+):** `arm64-v8a` (`jniLibs/arm64-v8a/libbranelift.so`, `bin/branelift`, `include/branelift.h`)
- **WebAssembly:** `wasm32-unknown-unknown` (`lib/branelift.wasm`, `include/branelift.h`)

## License

[MIT](LICENSE). Branelift builds on the architecture and design of Cranelift; see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
