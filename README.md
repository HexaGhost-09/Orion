# Orion Engine

[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![License: MPL-2.0](https://img.shields.io/badge/License-MPL--2.0-blue.svg)](https://www.mozilla.org/MPL/2.0/)
[![Status](https://img.shields.io/badge/status-early%20development-yellow)](docs/ROADMAP.md)

**Orion is an independent, open-source browser engine written in Rust.**

Our goal is to build a complete, embeddable web engine with its own HTML, DOM, CSS, style, layout, painting, compositing, networking, JavaScript integration, browser APIs, and security architecture.

Orion is not a Chromium, Blink, WebKit, or Gecko fork. It may use focused third-party libraries for supporting capabilities, but its browser-engine implementation is developed independently.

> **Project status:** Early development (Foundation + HTML/DOM). Orion **cannot render websites yet**. The current codebase provides the Cargo workspace, core engine lifecycle, configuration, structured errors, logging/diagnostics, platform abstraction, URL parsing, a DOM arena, and an initial WHATWG-inspired HTML tokenizer and tree builder.

## Project goals

- Standards-oriented implementation of the modern web platform.
- Modular Rust crates with clear ownership and test boundaries.
- Embedding APIs so other browsers and applications can use Orion.
- Cross-platform architecture, initially developed on Windows.
- Security designed into the architecture, including process isolation and sandboxing.
- Open development, reproducible tests, and public documentation.

## Implemented Workspace Architecture

| Crate | Responsibility |
|---|---|
| `error` | Structured `OrionError`, `ErrorKind`, machine-readable error codes, and `Result<T>` |
| `logging` | `LogLevel`, `LogFormat` (text/JSON), `LogRecord`, `LogSink` (`StderrSink`, `MemorySink`), and `Logger` |
| `config` | `EngineConfig`, `EngineConfigBuilder`, validation, `ORION_*` env overrides, and `key = value` file loading |
| `platform` | OS/architecture detection, CPU count, and cross-platform standard directory resolution |
| `url` | Structural URL parsing (`Scheme`, `Url`, `Origin`) with validation |
| `dom` | Arena-backed `Document`, `Node`, `DocumentType`, `Element`, `Text`, `Comment`, attributes, mutation, traversal, and basic selector queries |
| `html` | WHATWG-inspired state-machine `Tokenizer`, character reference decoder, and `TreeBuilder` |
| `css` | Experimental CSS declaration parser prototype |
| `core` | `Engine`, `EngineBuilder`, `EngineState` lifecycle, `SubsystemRegistry`, and `EngineDiagnostics` |
| `browser` | Minimal CLI development host (`apps/browser`); not the engine itself |

## HTML & DOM Support Status

**Implemented:**
- DOM tree with `Document`, `DocumentType`, `Element`, `Text`, `Comment`, deduplicated `Attribute` lists, parent/child/sibling links, `insert_before`/`remove_child`/`remove_node`, cycle checks, `descendants`/`ancestors` iterators, `text_content`, and basic queries (`get_element_by_id`, `get_elements_by_tag_name`, `get_elements_by_class_name`, `query_selector`).
- HTML state-machine tokenizer (`Data`, `Rcdata`, `Rawtext`, `ScriptData`, tag/attribute states, comments, bogus comments, and `DOCTYPE`).
- HTML character reference decoding (common named entities, decimal/hex numeric references, Windows-1252 C1 mapping, `U+FFFD` replacement, and attribute `=` boundary rules).
- Tree construction with `Initial`/`BeforeHtml`/`BeforeHead`/`InHead`/`Text`/`AfterHead`/`InBody`/`AfterBody`/`AfterAfterBody` modes, void elements, text coalescing, and basic malformed-markup recovery (implicit `html`/`head`/`body`/`p`, stray end tags, unclosed tags at EOF).

**Unsupported:**
- Adoption agency algorithm for misnested formatting elements (e.g. `<b><i></b></i>`).
- Foster parenting and full HTML `<table>`/`<select>`/`<template>` insertion modes.
- Foreign content namespaces (SVG and MathML).
- Streaming across chunked network buffers and `document.write()`.
- Full 2,000+ entry WHATWG named-entity table (currently covers common entities).

Additional planned components are documented in [Architecture](docs/ARCHITECTURE.md).

## Build and Validation

Requires a recent stable Rust toolchain and Cargo (see `rust-toolchain.toml` for `rustfmt` and `clippy`).

```sh
cargo fmt --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p browser
```

The current `browser` binary is a command-line development harness. Native windowing, GPU rendering, standards-compliant parsing, JavaScript, networking, and browser APIs will be introduced incrementally.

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
