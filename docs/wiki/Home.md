# Orion Engine Wiki

Welcome to the Orion Engine documentation.

Orion is an independent, open-source, full browser engine written primarily in Rust. It is intended to be embedded by independent browsers and applications. It is not a Chromium, Blink, WebKit, or Gecko fork.

## Documentation

- [Architecture](../ARCHITECTURE.md) — subsystem architecture, crate ownership, process model, embedding contract, and security requirements.
- [Roadmap](../ROADMAP.md) — staged milestones from the foundation through a stable 1.0 release.
- [Standards and compatibility](../STANDARDS.md) — standards references, implementation policy, WPT testing, and support-status vocabulary.
- [Contributing](../../CONTRIBUTING.md) — development setup and contribution principles.
- [Security](../../SECURITY.md) — current limitations and vulnerability reporting.

## Current status

Orion is pre-alpha. The repository contains a Cargo workspace, engine lifecycle scaffolding, a minimal DOM-shaped model, experimental HTML/CSS parser prototypes, and a command-line development host. It is not a production browser and is not suitable for arbitrary untrusted web content.

## Project principles

- Standards-based implementation.
- Modular Rust crates.
- Public embedding interfaces.
- Cross-platform architecture.
- Security and process isolation by design.
- Measured compatibility rather than unsupported claims.

The canonical documentation currently lives in the repository's docs directory. These pages are organized as a wiki-ready index.
