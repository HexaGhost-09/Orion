# Contributing to Orion

Orion is an early-stage browser-engine project. Architecture and crate boundaries matter; please discuss substantial design changes before implementation.

## Development setup

Install stable Rust with rustfmt and Clippy, clone the repository, then run:

    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets
    cargo test --workspace
    cargo build --workspace

## Contribution principles

- Keep browser UI out of engine crates.
- Respect crate ownership and dependency direction.
- Prefer small, reviewable commits.
- Add tests for behavior changes.
- Link implementation work to the relevant specification section.
- Document limitations and known deviations.
- Review dependency licenses and maintenance before adding crates.
- Avoid unsafe Rust; any exception requires a written safety justification and review.
- Do not claim standards compliance without conformance evidence.

## Current limitations

The HTML and CSS crates contain deliberately incomplete prototypes. They are not suitable for arbitrary websites or untrusted web content. Do not build product features on top of prototype behavior without first defining the correct standards-based implementation.

## Reporting bugs

Include the commit, operating system, Rust version, exact reproduction steps, expected behavior, actual behavior, and a minimized test case where possible.

## Pull requests

Pull requests should explain the architectural impact, tests added, specification references, and any known limitations. Keep unrelated formatting or refactoring out of functional changes.
