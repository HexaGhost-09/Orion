# Orion Stability and Compatibility Policy

**Status:** 1.0 planning requirements; not a declaration that Orion is stable.

This policy defines the conditions Orion must meet before publishing a 1.0.0 stable engine release. Until those conditions are satisfied, Orion remains pre-alpha and its APIs and behavior may change without compatibility guarantees.

## 1. Release channels

| Channel | Intended use | Compatibility |
|---|---|---|
| Development (main) | Active engineering and integration | No compatibility guarantee |
| Pre-release (0.x.y-*) | Early adopter testing and feedback | Breaking changes are allowed and must be called out |
| Stable (1.x.y) | Production use of explicitly supported capabilities | SemVer and documented support policy apply |

A release is stable only when the release checklist is satisfied and the maintainers explicitly approve the release. A green CI run alone is not sufficient.

## 2. Semantic versioning

Stable releases use Semantic Versioning:

- **MAJOR:** incompatible changes to a previously stable public API or a documented stable behavior contract.
- **MINOR:** backward-compatible public API additions and new supported capabilities.
- **PATCH:** backward-compatible bug fixes, security fixes, and documentation corrections.

Before 1.0.0, the project may make breaking changes in 0.x releases. Such changes must be documented in release notes. The project must not imply that pre-1.0 APIs are stable.

Every release must have a version tag, release notes, and a list of known limitations. Release notes must identify breaking changes, deprecations, security-relevant changes, and migration steps.

## 3. Public API compatibility

The public API is the explicitly documented surface exposed by the embed crate and any other modules explicitly designated public by the project.

Before 1.0.0, maintainers must:

- Publish API documentation and a minimal embedding example.
- Define which types, traits, methods, callbacks, and configuration fields are public and supported.
- Keep implementation details private where practical.
- Avoid exposing internal crate types across the embedding boundary unless their compatibility is intentionally guaranteed.
- Document ownership, threading, lifecycle, error, and shutdown behavior.
- Add API compatibility tests for supported public contracts.

For 1.x:

- Existing public APIs remain source-compatible throughout a minor release line, except for documented security-critical exceptions.
- Deprecated APIs remain available until the next major release where practical; deprecation must include a replacement and migration guidance.
- Behavior changes that can break hosts must be treated as compatibility changes, even if Rust signatures remain unchanged.
- Internal crates and undocumented interfaces are not covered by the public API guarantee.

**ABI policy:** Rust source-level API compatibility does not imply a stable binary ABI. Orion 1.0 does not promise a stable C ABI or binary compatibility across compiler versions, targets, or builds. A separately versioned C ABI would require its own design and policy.

## 4. Platform support policy

A platform is supported only when it is named in the release support matrix and passes the release qualification suite on maintained CI runners.

The support matrix for each stable release must state:

- Operating system and minimum supported version.
- CPU architecture and target triple.
- Supported graphics backend and required system capabilities.
- Whether the target is tier 1 (release-blocking CI), tier 2 (best-effort CI), or experimental (not production-supported).
- Known platform-specific limitations.

A successful compile is not sufficient to claim runtime support. Tier 1 platforms must pass build, unit, integration, and relevant rendering/security tests. Unsupported platforms must be labelled explicitly; maintainers must not infer support from Rust portability alone.

## 5. Web standards and compatibility claims

Orion must publish a standards support matrix for every stable release. Each entry must identify the feature, specification reference, implementation status, test coverage, known deviations, and last-tested revision.

Use the status vocabulary in docs/STANDARDS.md. A feature may be described as stable only when its declared supported subset has regression coverage and its known limitations are documented.

Do not use broad claims such as “HTML5 compliant” or “fully web compatible” without a published, reproducible conformance result. WPT failures and expected failures must remain visible with rationale and tracking references.

## 6. Reliability and performance

Before 1.0.0, maintainers must define and publish:

- A representative workload set and baseline hardware/software configuration.
- Startup, navigation, layout, rendering, memory, and shutdown measurements where those capabilities exist.
- Regression thresholds and how noisy measurements are handled.
- Resource limits and expected failure behavior for malformed or oversized input.
- A policy for crash, hang, data-loss, and resource-leak regressions.

Performance numbers must include the tested commit, target, configuration, and measurement method. Do not compare results from materially different environments as if they were equivalent.

## 7. Deprecation and migration

Every breaking change after 1.0.0 requires:

1. A documented reason and impact assessment.
2. A migration path or explicit statement that none is available.
3. Updated API documentation and examples.
4. Release notes identifying affected versions.
5. A major-version change unless a documented security exception applies.

Configuration formats and persisted data formats must be versioned before they are relied upon by stable consumers. Migration must fail safely and must not silently discard user data.

## 8. 1.0 exit criteria

The 1.0.0 release must not be approved until all applicable items are complete:

- [ ] Public embedding API is documented, versioned, and covered by compatibility tests.
- [ ] API ownership, threading, lifecycle, errors, and shutdown semantics are documented.
- [ ] Tiered OS/architecture/graphics support matrix is published and tested.
- [ ] Standards support matrix and known deviations are published.
- [ ] Required unit, integration, regression, and selected WPT suites pass on tier 1 platforms.
- [ ] Security threat model and review are complete; all release-blocking findings are resolved.
- [ ] Fuzzing exists for security-sensitive parsers and decoders, with tracked coverage and crash triage.
- [ ] Dependency, license, and supply-chain reviews are complete.
- [ ] Release artifacts can be rebuilt from a tagged source revision using documented instructions.
- [ ] Checksums, release notes, known limitations, and migration guidance are published.
- [ ] Performance and reliability baselines are recorded.
- [ ] Maintainers complete and record the release checklist in docs/RELEASE-CHECKLIST.md.

Any unmet mandatory criterion blocks the stable release. Exceptions must be explicit, justified, and approved by maintainers; security-critical requirements cannot be waived for convenience.
