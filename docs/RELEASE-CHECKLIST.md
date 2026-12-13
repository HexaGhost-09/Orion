# Orion 1.0 Release Checklist

This checklist is a release gate, not a promise that the current repository already satisfies it. Complete it against the exact commit intended for release and retain the evidence in the release record.

## A. Scope and readiness

- [ ] Release scope and supported use cases are stated.
- [ ] Public embedding API surface is identified; experimental/internal APIs are labelled.
- [ ] Known limitations and unsupported web features are published.
- [ ] No known release-blocking correctness, crash, data-loss, or security defects remain.
- [ ] Maintainers approve the release candidate.

## B. API and compatibility

- [ ] Public API documentation builds without warnings.
- [ ] Embedding example builds and runs on every tier 1 platform.
- [ ] API compatibility tests pass.
- [ ] Ownership, threading, lifecycle, error, and shutdown contracts are documented.
- [ ] SemVer classification, deprecations, and migration notes are reviewed.
- [ ] No stable API accidentally exposes internal implementation types.
- [ ] ABI limitations are stated; no unsupported binary-compatibility claim is made.

## C. Platform and standards

- [ ] OS, minimum version, architecture, and graphics backend support matrix is published.
- [ ] All tier 1 platform jobs pass.
- [ ] Runtime tests are run; compile-only success is not used as proof of support.
- [ ] Standards support matrix is updated with test counts, deviations, and last-tested commit.
- [ ] Selected WPT and project regression suites pass at the declared thresholds.
- [ ] Expected failures have rationale and tracking references.

## D. Security review

- [ ] Threat model covers untrusted documents, scripts, network responses, parsers, decoders, storage, IPC, and host integration.
- [ ] Trust boundaries, process privileges, and capability boundaries are documented.
- [ ] Renderer isolation and sandbox enforcement are tested for the platforms claimed to be production-supported.
- [ ] IPC authentication, validation, size limits, and handle/resource ownership are reviewed where IPC is used.
- [ ] Same-origin and site-isolation guarantees are tested before claiming those protections.
- [ ] Parser and decoder fuzz targets are run; crashes are triaged and fixed or explicitly assessed.
- [ ] Dependency vulnerabilities, licenses, provenance, and update status are reviewed.
- [ ] All critical/high security findings are fixed and verified; remaining findings have documented risk acceptance.
- [ ] Security reporting and incident-response contacts/process are current.

## E. Build and artifact integrity

- [ ] CI passes formatting, workspace checks, Clippy, tests, and documentation on tier 1 platforms.
- [ ] Release is built from a clean, immutable version tag.
- [ ] Dependency resolution is locked and the lockfile is committed where applicable.
- [ ] Build instructions and required toolchain versions are documented.
- [ ] Release build can be reproduced using the documented environment and process.
- [ ] Artifacts include checksums and are linked to the exact source tag/commit.
- [ ] Any generated SBOM or provenance attestation is reviewed and published when available.
- [ ] No secrets, debug credentials, or unintended development configuration are present in artifacts.

## F. Reliability and performance

- [ ] Representative performance workloads and environment are documented.
- [ ] Startup, rendering, memory, and shutdown baselines are recorded for supported capabilities.
- [ ] Regression thresholds and known measurement limitations are stated.
- [ ] Resource exhaustion and malformed-input behavior are tested.
- [ ] No known reproducible crash, hang, or resource leak remains in supported workflows.

## G. Publication and post-release

- [ ] Version follows SemVer and matches the release tag.
- [ ] Release notes include highlights, breaking changes, fixes, security notes, and limitations.
- [ ] Upgrade and migration instructions are published.
- [ ] Standards and platform support matrices match the released artifacts.
- [ ] Security policy identifies supported release versions and vulnerability reporting route.
- [ ] A post-release issue/incident triage owner is assigned.
- [ ] Maintainer approval and checklist evidence are recorded.

## Release decision

**Do not publish 1.0.0** while any mandatory security, API, platform, or release-integrity gate is incomplete. A passing CI run is necessary but does not by itself establish stability or security.
