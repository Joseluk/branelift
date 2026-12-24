<p align="center">
  <img src="assets/cover.svg" width="830" alt="Branelift, a red origami crane with drops of blood">
</p>

<p align="center">
  <b>A native code generator for compilers and virtual machines, written in Blood.</b>
</p>

<p align="center">
  <a href="https://github.com/anomalyco/blood"><img alt="Language: Blood" src="https://img.shields.io/badge/language-Blood-dc1f3a?style=flat-square"></a>
  <a href="#status"><img alt="Status: planning" src="https://img.shields.io/badge/status-planning-636b74?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
</p>

Branelift will turn a program's intermediate representation (IR) into machine code that a CPU
can run directly. It will handle tasks such as choosing CPU instructions and deciding which
values to keep in registers.

- **Just-in-time (JIT)** compilation lets a virtual machine compile code while a program runs.
  For example, it could use Branelift to compile a frequently executed loop once, then run the
  native code on each subsequent pass.
- **Ahead-of-time (AOT)** compilation lets a compiler generate native code before a program runs.
  It could use Branelift to produce an object file that a linker combines with other files into
  an executable.

Branelift is a planned port of [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift)
from Rust to [Blood](https://github.com/anomalyco/blood).

## Status

Only the workspace and project files are in place. There is no compiler to build or run yet.

## Repository layout

- [`pkg/`](pkg/) will hold the Blood packages.
- [`tools/`](tools/) will hold tools for comparing Branelift with Cranelift.

## License

[MIT](LICENSE).
