# Orion 0.7–1.0 Foundation Interfaces

This document records the first code-level contracts for later roadmap milestones.
These are scaffolds with documented APIs and focused unit tests, not completed browser features.

## 0.7 — Graphics, compositor, and media foundations

- `graphics`: image resource metadata, lifecycle states, bounded SVG source container,
  Canvas 2D command vocabulary, and audio/video source descriptors.
- `compositor`: stable layer identifiers, validated bounds and opacity, deterministic
  z-order, and damage-region tracking.

Not implemented: GPU device creation, native surfaces, presentation, image decoding,
SVG parsing/rendering, Canvas execution, audio/video decoding or playback.

## 0.8 — Security, process, and IPC foundations

- `security`: process-role vocabulary, restrictive renderer capability defaults,
  and normalized origin keys.
- `ipc`: versioned message envelopes, endpoint routing metadata, and payload-size
  validation.

Not implemented: OS sandbox enforcement, child-process lifecycle, authenticated
transport, serialization, handle passing, site isolation, or accessibility tree
integration. Policy structs are declarations, not a security boundary.

## 0.9 — Embedding foundation

- `embed`: host-facing `OrionEngine` facade for initialization, diagnostics,
  URL parsing, rendering, and explicit shutdown.
- The facade depends on the engine's public API and avoids exposing subsystem
  implementation details in its method signatures.

Not implemented: navigation sessions, input forwarding, permission/download callbacks,
surface presentation, asynchronous lifecycle notifications, or ABI stability.

## 1.0 — Stability work remains

These foundations do not make Orion 1.0-ready. Before stable release, the project
still needs API versioning and compatibility guarantees, platform support policy,
security review, fuzzing, release reproducibility, standards coverage reporting,
performance baselines, and upgrade/migration documentation.
