# Orion Engine Wiki

Welcome to the Orion Engine documentation.

Orion is an independent, open-source, full browser engine written primarily in Rust. It is intended to be embedded by independent browsers and applications. It is not a Chromium, Blink, WebKit, or Gecko fork.

## Documentation

- [Architecture](Architecture) — subsystem architecture, crate ownership, process model, embedding contract, and security requirements.
- [Roadmap](Roadmap) — staged milestones from the foundation through a stable 1.0 release.
- [Standards and compatibility](Standards) — standards references, implementation policy, WPT testing, and support-status vocabulary.
- [Contributing](Contributing) — development setup and contribution principles.
- [Security](Security) — current limitations and vulnerability reporting.

## Current status

Orion is pre-alpha. The repository contains a Cargo workspace, engine lifecycle scaffolding, a minimal DOM-shaped model, experimental HTML/CSS parser prototypes, and a command-line development host. It is not a production browser and is not suitable for arbitrary untrusted web content.

## Project principles

- Standards-based implementation.
- Modular Rust crates.
- Public embedding interfaces.
- Cross-platform architecture.
- Security and process isolation by design.
- Measured compatibility rather than unsupported claims.

These pages are prepared for publication in the GitHub Wiki. The canonical source documents are also maintained in the repository under docs/.
