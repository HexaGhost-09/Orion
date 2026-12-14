# Orion Engine

![image](docs/assets/9971.jpeg)

[![CI](https://github.com/HexaGhost-09/Orion/actions/workflows/ci.yml/badge.svg)](https://github.com/HexaGhost-09/Orion/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![License: MPL-2.0](https://img.shields.io/badge/License-MPL--2.0-blue.svg)](https://www.mozilla.org/MPL/2.0/)
[![Status](https://img.shields.io/badge/status-early%20development-yellow)](docs/ROADMAP.md)

**Orion is an independent, open-source browser engine written in Rust.**

Our goal is to build a complete, embeddable web engine with its own HTML, DOM, CSS, style, layout, painting, compositing, networking, JavaScript integration, browser APIs, and security architecture.

Orion is not a Chromium, Blink, WebKit, or Gecko fork. It may use focused third-party libraries for supporting capabilities, but its browser-engine implementation is developed independently.

> **Project status:** Early development (foundation through initial rendering pipeline). Orion **cannot render arbitrary websites yet**. The repository contains working foundations for engine lifecycle, configuration, diagnostics, URL/network loading, DOM, HTML/CSS parsing, style resolution, basic layout, and software display-list rasterization. Later-stage graphics, security, IPC, and embedding crates currently provide partial interfaces or scaffolding rather than complete browser capabilities.

## Development progress

The charts below summarize the current repository state and roadmap. They are committed SVG assets, so GitHub renders them directly in this README.

### Milestone progress

![Orion milestone progress](https://raw.githubusercontent.com/HexaGhost-09/Orion/main/docs/assets/milestone-progress.svg)

### Workspace subsystem map

![Orion subsystem implementation treemap](https://raw.githubusercontent.com/HexaGhost-09/Orion/main/docs/assets/subsystem-treemap.svg)

### Browser rendering pipeline

![Orion rendering pipeline status](https://raw.githubusercontent.com/HexaGhost-09/Orion/main/docs/assets/rendering-pipeline.svg)

**How to read these charts**
- **Implemented** means a usable foundation exists for the documented subset; it does not mean full standards support.
- **Partial** means the subsystem works for a limited feature set and has documented gaps.
- **Scaffold** means interfaces, contracts, or policy types exist, while the production implementation remains pending.
- **Planned** means the capability is not implemented yet.
- Milestone percentages are qualitative engineering estimates based on the roadmap and documented implementation state. They are not test pass rates, code coverage, or a claim of standards compliance.
- The charts are maintained with the repository documentation and must be revised when implementation status changes.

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
| `url` | Structural URL parsing, relative URL resolution, canonical serialization, credential redaction, and `Origin` |
| `network` | HTTP/1.1 `GET` client, redirect/downgrade security, `TlsPolicy`/`TlsConnector`, `MemoryCache`, and `ResourceLoader` |
| `dom` | Arena-backed `Document`, `Node`, `DocumentType`, `Element`, `Text`, `Comment`, attributes, mutation, traversal, and basic selector queries |
| `html` | WHATWG-inspired state-machine `Tokenizer`, character reference decoder, and `TreeBuilder` |
| `css` | CSS tokenizer, selector AST/specificity, typed property values, and error-recovering `Stylesheet` parser |
| `style` | Stylesheet association, selector matching, cascade, inheritance, initial values, and `ComputedStyle` resolution |
| `layout` | Independent `LayoutTree`, configurable `Viewport`, block/inline normal flow, box model, text wrapping, and overflow flags |
| `paint` | Backend-independent `DisplayList`, render-tree painter, `RenderBackend` trait, and `SoftwareBackend` RGBA8 rasterizer |
| `core` | `Engine`, `EngineBuilder`, `EngineState` lifecycle, `SubsystemRegistry`, and `EngineDiagnostics` |
| `javascript` | Initial crate boundary for the future JavaScript runtime adapter; browser bindings and execution integration remain pending |
| `graphics` | Initial image, SVG, Canvas, and media resource contracts; decoding and execution remain pending |
| `compositor` | Initial layer and damage-region contracts; compositing and presentation remain pending |
| `security` | Process-role, origin, and sandbox policy foundations; OS enforcement remains pending |
| `ipc` | Versioned message-envelope and payload-validation foundations; transport and process integration remain pending |
| `embed` | Initial host-facing `OrionEngine` facade; navigation, callbacks, and stable API guarantees remain pending |
| `browser` | Minimal CLI development host (`apps/browser`); not the engine itself |

## HTML & DOM Support Status

**Implemented:**
- DOM tree with `Document`, `DocumentType`, `Element`, `Text`, `Comment`, deduplicated `Attribute` lists, parent/child/sibling links, `insert_before`/`remove_child`/`remove_node`, cycle checks, `descendants`/`ancestors` iterators, `text_content`, and basic queries (`get_element_by_id`, `get_elements_by_tag_name`, `get_elements_by_class_name`, `query_selector`).
- HTML serialization through `serialize()` and `serialize_document()`, including text/attribute escaping, comments, doctypes, and void-element handling.
- HTML state-machine tokenizer (`Data`, `Rcdata`, `Rawtext`, `ScriptData`, tag/attribute states, comments, bogus comments, and `DOCTYPE`).
- HTML character reference decoding (common named entities, decimal/hex numeric references, Windows-1252 C1 mapping, `U+FFFD` replacement, and attribute `=` boundary rules).
- Tree construction with `Initial`/`BeforeHtml`/`BeforeHead`/`InHead`/`Text`/`AfterHead`/`InBody`/`AfterBody`/`AfterAfterBody` modes, void elements, text coalescing, and basic malformed-markup recovery (implicit `html`/`head`/`body`/`p`, stray end tags, unclosed tags at EOF).

**Unsupported:**
- Adoption agency algorithm for misnested formatting elements (e.g. `<b><i></b></i>`).
- Foster parenting and full HTML `<table>`/`<select>`/`<template>` insertion modes.
- Foreign content namespaces (SVG and MathML).
- Streaming across chunked network buffers and `document.write()`.
- Full 2,000+ entry WHATWG named-entity table (currently covers common entities).

## CSS & Style Support Status

**Implemented:**
- CSS tokenizer with comment stripping (`/* ... */`), whitespace normalization, dimensions, percentages, hex/hash tokens, strings, and `rgb()`/`rgba()` functions.
- Selectors: universal (`*`), type, class (`.class`), ID (`#id`), compound selectors, descendant (` `) and child (`>`) combinators, and selector lists.
- Structured properties: `display`, `color`, `background-color`, `width`, `height`, `margin`, `padding`, `border`, `font-size`, `font-family`, `font-weight`, and `text-align` (plus `inherit`, `initial`, and `!important`).
- Invalid declaration and unsupported at-rule recovery.
- Separate `style` crate handling `<style>` collection, selector matching, specificity `(id, class, type)`, origin/specificity/source-order cascade, inheritance, initial values, and `px`/`em`/`rem` resolution.

**Unsupported:**
- Pseudo-classes (`:hover`, `:nth-child()`), pseudo-elements (`::before`), and attribute selectors.
- At-rules (`@media`, `@import`, `@font-face`, `@keyframes`).
- CSS custom properties (`--var` / `var()`), `calc()`, and `hsl()`/`oklch()` colors.
- Longhand `margin-*` / `padding-*` / `border-*` sub-properties.

## Layout Engine Support Status

**Implemented:**
- Independent `LayoutTree` / `LayoutBox` representation separated from `dom::Node`.
- Configurable `Viewport` dimensions.
- Block formatting context and normal vertical flow (`width`, `height`, `margin`, `padding`, `border`, `margin: auto` horizontal centering).
- Inline formatting context with word wrapping, `text-align`, and `AnonymousBlock` wrapping for mixed block/inline children.
- Basic horizontal and vertical overflow detection (`overflow_x`, `overflow_y`).

**Unsupported (Planned for Future Milestones):**
- Flexbox (`display: flex`) and CSS Grid (`display: grid`).
- Positioning (`relative`, `absolute`, `fixed`, `sticky`, `z-index`).
- CSS Tables (`display: table`, `table-row`, `table-cell`).
- Multicolumn layout (`column-count`, `column-width`).
- Vertical margin collapsing, floats, and real font shaping/rasterization.

## Rendering Pipeline Support Status

**Implemented:**
- Separated pipeline: `DOM -> CSS -> Style -> Layout -> DisplayList -> RenderBackend`.
- `DisplayList` commands: `FillRect`, `DrawBorder`, `DrawText`, `PushClip`, and `PopClip`.
- `build_display_list()` traversing `LayoutTree` in basic painting order (viewport clip/canvas -> background -> border -> overflow clip -> text/children).
- `RenderBackend` trait and `SoftwareBackend` (RGBA8 CPU rasterizer with alpha blending and clip-stack intersection).

**Unsupported:**
- Hardware GPU backend (`wgpu` planned) and native window surface presentation.
- Font shaping and glyph rasterization (`rustybuzz` / `swash` planned; `SoftwareBackend` currently records `DrawText` commands without drawing glyphs).
- `border-radius`, box shadows, gradients, images, and `z-index` stacking contexts.

## Networking & URL Support Status

**Implemented:**
- `url`: Scheme, authority (credentials, host, IPv6, port), normalized path, query, fragment, relative URL resolution, canonical serialization, and `redacted_for_logging()`.
- `network`: Synchronous HTTP/1.1 `GET` over TCP with connect/read/write timeouts, status/header validation, `Content-Length` and `Transfer-Encoding: chunked` body parsing, size limits, redirect handling (with non-HTTP(S) and HTTPS-to-HTTP downgrade protection), `MemoryCache` (`Cache-Control`), `TlsPolicy` / `TlsConnector`, and `ResourceLoader` (`HtmlDocument`, `CssStylesheet`, `Image`, `Font`).

**Unsupported (Planned for Future Milestones):**
- Built-in TLS library (`rustls` integration pending; `https://` requires a configured `TlsConnector`).
- HTTP/2, HTTP/3, `POST`/other HTTP methods, cookies, and `gzip`/`brotli` decompression.
- Async I/O runtime integration and full WHATWG IDNA/percent-encoding normalization.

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
- [0.7–1.0 foundation interfaces](docs/FOUNDATION-0.7-1.0.md)
- [Standards and testing strategy](docs/STANDARDS.md)
- [Stability and compatibility policy](docs/STABILITY.md)
- [1.0 release checklist](docs/RELEASE-CHECKLIST.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)

## Contributing

Contributions are welcome, but please read the architecture and roadmap before proposing a new subsystem. Early changes should include tests and should preserve crate boundaries.

## License

The project is intended to use the Mozilla Public License 2.0 (MPL-2.0). See [LICENSE](LICENSE).
