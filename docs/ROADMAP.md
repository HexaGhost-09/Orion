# Orion Engine Roadmap

This roadmap describes intended engineering milestones. Versions are targets, not delivery-date promises. A milestone is complete only when its acceptance criteria and tests pass.

## 0.1.0 — Foundation
- Establish Cargo workspace and crate ownership.
- Engine lifecycle and configuration.
- Platform abstraction.
- Development shell.
- Logging, diagnostics, and error conventions.
- CI for formatting, linting, tests, and builds.
- Architecture and contributor documentation.

Acceptance: contributors can clone, build, test, and run the development harness on the supported development platform.

## 0.2.0 — Document foundation
- HTML tokenizer based on WHATWG HTML states.
- HTML tree construction and error recovery.
- DOM node/document model.
- DOM mutation algorithms.
- Parser conformance tests.
- Initial WPT integration.

Acceptance: selected HTML and DOM test subsets pass with documented exclusions.

## 0.3.0 — CSS and style
- CSS tokenizer and parser based on CSS Syntax.
- Selectors and selector matching.
- Cascade, inheritance, and computed values.
- Stylesheet association and invalidation.
- CSS parser and cascade tests.

Acceptance: supported CSS features have specification-linked tests and reproducible computed-style results.

## 0.4.0 — Layout and painting
- Layout tree and box model.
- Block and inline formatting foundations.
- Text shaping and line breaking.
- Display list and paint commands.
- Image and basic text painting.
- Layout and pixel-reference tests.

Acceptance: local test documents render deterministically for the supported subset.

## 0.5.0 — JavaScript and events
- JavaScript runtime adapter.
- Web IDL binding strategy.
- DOM bindings and event dispatch.
- Task and microtask scheduling.
- Basic browser APIs.
- Script loading and execution ordering.

Acceptance: selected DOM, event, and ECMAScript integration tests pass.

## 0.6.0 — Networking and web APIs
- URL and Fetch integration.
- HTTP/HTTPS and TLS.
- Resource loading and redirects.
- Cookies and cache foundations.
- Forms and navigation.
- Storage API foundations.

Acceptance: controlled integration tests can load local and test-server resources safely.

## 0.7.0 — Graphics and media

**Status: foundation interfaces added; implementation pending.** See [0.7–1.0 foundation interfaces](FOUNDATION-0.7-1.0.md).
- Compositor and GPU backend.
- Scrolling and invalidation.
- SVG and Canvas foundations.
- Image decoding integration.
- Audio/video architecture.
- GPU and rendering regression tests.

Acceptance: rendering and graphics behavior is tested across supported backends.

## 0.8.0 — Security and portability

**Status: policy and IPC contracts added; OS enforcement and process isolation pending.** See [0.7–1.0 foundation interfaces](FOUNDATION-0.7-1.0.md).
- Multi-process architecture.
- Sandboxed renderer.
- Typed IPC and validation.
- Origin and site isolation.
- Linux and macOS platform ports.
- Accessibility foundations.
- Fuzzing and security testing.

Acceptance: threat model, isolation tests, and platform support matrix are published.

## 0.9.0 — Embedding preview

**Status: initial host-facing facade added; navigation and host callbacks pending.** See [0.7–1.0 foundation interfaces](FOUNDATION-0.7-1.0.md).
- Public embedding API.
- Host rendering surface contract.
- Input, navigation, permission, and download callbacks.
- API documentation and examples.
- Compatibility dashboard.
- Performance baselines.

Acceptance: an independent sample host can embed Orion without depending on Orion Shell internals.

## 1.0.0 — Stable engine

**Status: requirements documented; implementation and release qualification pending.** See [Stability and compatibility policy](STABILITY.md), [1.0 release checklist](RELEASE-CHECKLIST.md), and [Security policy](../SECURITY.md).
- Documented and versioned public embedding API with compatibility tests.
- Defined SemVer, deprecation, migration, and ABI policy.
- Published tiered OS, architecture, and graphics support matrix.
- Security threat model, review, fuzzing, dependency review, and incident process.
- Reproducible tagged release builds with artifact checksums and release notes.
- Published standards support matrix with measurable test results and known deviations.
- Compatibility, reliability, and performance reporting.
- Upgrade and migration documentation.

Orion 1.0 does not imply complete support for every web standard. It means the declared supported platform and API surface meet the published stability and security criteria. A passing CI run alone is not sufficient for a stable release.

## Immediate sprint: foundation hardening
1. Confirm workspace builds on stable Rust.
2. Add CI for fmt, Clippy, tests, and build.
3. Add crate-level documentation and license metadata.
4. Define error and diagnostics conventions.
5. Add parser prototype tests and label their limitations.
6. Introduce platform/window and GPU prototypes behind isolated crates.
7. Publish the architecture and standards support matrix.
