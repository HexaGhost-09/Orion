# Standards and Compatibility Strategy

Orion aims to implement the open web platform as specified by the relevant standards bodies. Standards are living documents; implementation work must pin the exact specification sections and tests used for each feature.

## Primary specifications

| Area | Specification |
|---|---|
| HTML | WHATWG HTML Living Standard — https://html.spec.whatwg.org/ |
| DOM | WHATWG DOM Standard — https://dom.spec.whatwg.org/ |
| CSS | W3C CSS specifications — https://www.w3.org/Style/CSS/ |
| CSS syntax | CSS Syntax Module — https://www.w3.org/TR/css-syntax-3/ |
| Selectors | Selectors Level 4 — https://www.w3.org/TR/selectors-4/ |
| ECMAScript | ECMA-262 — https://tc39.es/ecma262/ |
| URL | WHATWG URL Standard — https://url.spec.whatwg.org/ |
| Fetch | WHATWG Fetch Standard — https://fetch.spec.whatwg.org/ |
| Encoding | WHATWG Encoding Standard — https://encoding.spec.whatwg.org/ |
| Web IDL | Web IDL — https://webidl.spec.whatwg.org/ |
| Web platform tests | https://web-platform-tests.org/ |

Graphics and media work should additionally track the relevant W3C and Khronos specifications, including Canvas, WebGL, WebGPU, SVG, Web Audio, and WebRTC as implementation scope expands.

## Implementation policy

- Implement normative behavior; do not create incompatible Orion-only semantics.
- Record the specification section and relevant tests for each feature.
- Distinguish parsed, partially implemented, interoperable, and unsupported behavior.
- Preserve web-compatible error handling and malformed-input recovery.
- Avoid marking a feature supported based only on a hand-written happy-path test.
- Track known deviations publicly.

## Feature status vocabulary

- **Not started:** no implementation.
- **Prototype:** exploratory code; no compatibility claim.
- **Partial:** a documented subset is implemented.
- **Tested:** relevant automated tests pass for the declared subset.
- **Interoperable:** implementation passes a meaningful conformance subset and behavior has been compared with other engines.
- **Stable:** supported behavior is covered by regression tests and release policy.

## Testing strategy

Use Web Platform Tests (WPT) as the primary cross-browser compatibility suite. Upstream tests should be imported or referenced without silently modifying expected results.

Testing layers:
1. Unit tests for algorithms and data structures.
2. Parser and tokenizer tests.
3. Specification-derived tests.
4. DOM and web API integration tests.
5. Layout geometry tests.
6. Pixel and rendering regression tests.
7. Multi-process and security tests.
8. WPT subsets tracked by feature and test expectation.

Every expected failure should have a reason, owner, and issue reference. Do not hide failures by broadly disabling test directories.

## Compatibility reporting

Publish a support matrix that identifies:
- Specification and feature.
- Implementation status.
- Passing and failing test counts.
- Known deviations.
- Supported operating systems and graphics backends.
- Last tested commit.

Do not claim broad HTML5, CSS, JavaScript, or WPT compliance until measurements support that claim.
