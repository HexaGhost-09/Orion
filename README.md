# Orion Engine

[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![License: MPL-2.0](https://img.shields.io/badge/License-MPL--2.0-blue.svg)](https://www.mozilla.org/MPL/2.0/)
[![Status](https://img.shields.io/badge/status-early%20development-yellow)](docs/ROADMAP.md)

**Orion is an independent, open-source browser engine written in Rust.**

Our goal is to build a complete, embeddable web engine with its own HTML, DOM, CSS, style, layout, painting, compositing, networking, JavaScript integration, browser APIs, and security architecture.

Orion is not a Chromium, Blink, WebKit, or Gecko fork. It may use focused third-party libraries for supporting capabilities, but its browser-engine implementation is developed independently.

> **Project status:** pre-alpha. The current code is an architectural and API foundation, not a production browser engine and not yet suitable for general web browsing.

## Project goals

- Standards-oriented implementation of the modern web platform.
- Modular Rust crates with clear ownership and test boundaries.
- Embedding APIs so other browsers and applications can use Orion.
- Cross-platform architecture, initially developed on Windows.
- Security designed into the architecture, including process isolation and sandboxing.
- Open development, reproducible tests, and public documentation.

## Workspace

| Crate | Responsibility |
|---|---|
| `orion-core` | Engine lifecycle and top-level coordination |
| `orion-dom` | Document and node model |
| `orion-html` | HTML tokenization and parsing |
| `orion-css` | CSS syntax and declarations |
| `orion-shell` | Minimal development host; not the engine itself |

Additional planned components are documented in [Architecture](docs/ARCHITECTURE.md).

## Build

Requires a recent stable Rust toolchain and Cargo.

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo build --workspace
cargo run -p orion-shell
```

The current shell is a development harness. Native windowing, GPU rendering, standards-compliant parsing, JavaScript, networking, and browser APIs will be introduced incrementally.

## Documentation

- [Architecture and project boundaries](docs/ARCHITECTURE.md)
- [Development roadmap](docs/ROADMAP.md)
- [Standards and testing strategy](docs/STANDARDS.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)

## Contributing

Contributions are welcome, but please read the architecture and roadmap before proposing a new subsystem. Early changes should include tests and should preserve crate boundaries.

## License

The project is intended to use the Mozilla Public License 2.0 (MPL-2.0). See [LICENSE](LICENSE).
