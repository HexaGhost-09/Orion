# Security Policy

Orion is pre-alpha and is not safe for general-purpose browsing. Do not use this code to process untrusted web content in a security-sensitive environment.

## Reporting a vulnerability

Do not publish exploit details in public issues. Use GitHub private vulnerability reporting for this repository when available. Include the affected commit, reproduction steps, impact, and relevant logs. If private reporting is unavailable, contact the maintainers through a private channel before disclosing details publicly.

## Security development principles

- Treat all network and document input as untrusted.
- Keep parsing and rendering boundaries explicit.
- Do not execute untrusted scripts until policy and isolation controls exist.
- Design process separation and sandboxing before production browsing.
- Validate IPC messages and enforce capability boundaries.
- Apply resource limits to parsers, decoders, and script execution.
- Track and update third-party dependencies.
- Add fuzzing and security regression tests as parsers mature.

## 1.0 security review requirements

Before a stable release, maintainers must complete and record a security review covering:

- Threat modelling for hostile HTML, CSS, scripts, network responses, images, fonts,
  media, storage, IPC, and embedder-provided callbacks.
- Trust boundaries, process privileges, sandbox enforcement, origin/site isolation,
  and capability restrictions on every platform claimed as production-supported.
- Input validation, parser/decoder resource limits, IPC message validation, and safe
  failure behavior under malformed or oversized input.
- Fuzzing coverage for security-sensitive parsers, decoders, URL handling, and IPC
  boundaries, with crashes triaged and regression tests added.
- Third-party dependency vulnerabilities, license obligations, maintenance health,
  and software supply-chain risks.
- Review of security-sensitive changes by a maintainer other than the author where
  project staffing permits, with findings and remediation recorded.

Critical and high-severity findings must be fixed and verified before release.
Remaining findings require a written impact assessment and explicit maintainer risk
acceptance. A review must not be described as an external audit unless an independent
external audit actually occurred.

## Incident response

For a confirmed vulnerability, maintainers should assess impact and affected release
versions, prepare and test a fix, coordinate disclosure with the reporter, publish a
security advisory when appropriate, and release patched versions. Security fixes
must be prioritized over ordinary feature work. Do not disclose exploit details
before a fix or coordinated disclosure decision.

## Supported versions

There are currently no production-supported Orion releases. The supported-version
window and security-fix policy must be published with the first stable release.
Until then, all builds are experimental and carry no production security guarantee.

See [the 1.0 release checklist](docs/RELEASE-CHECKLIST.md) for the release evidence
required.
