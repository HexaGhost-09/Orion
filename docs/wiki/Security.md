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

## Supported versions

There are currently no production-supported Orion releases. Security fixes and supported-version policy will be defined before a stable release.
