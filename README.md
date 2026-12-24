<p align="center">
  <img src="assets/logo.svg" width="320" alt="Branelift">
</p>

<p align="center">
  <b>A port of Cranelift to Blood.</b>
</p>

<p align="center">
  <a href="https://github.com/anomalyco/blood"><img alt="Language: Blood" src="https://img.shields.io/badge/language-Blood-dc1f3a?style=flat-square"></a>
  <a href="#status"><img alt="Status: planning" src="https://img.shields.io/badge/status-planning-636b74?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-dc1f3a?style=flat-square"></a>
</p>

Branelift is a project to bring [Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift)
from Rust to [Blood](https://github.com/anomalyco/blood). The goal is to turn Cranelift IR into
native machine code, either at runtime (JIT) or ahead of time (AOT).

## Status

Only the workspace and project files are in place. There is no compiler to build or run yet.

## Repository layout

- [`pkg/`](pkg/) will hold the Blood packages.
- [`tools/`](tools/) will hold tools for comparing Branelift with Cranelift.

## License

[MIT](LICENSE).
