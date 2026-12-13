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

## 1.0 — Stability requirements documented; qualification pending

The 1.0 requirements are now defined in:

- [Stability and compatibility policy](STABILITY.md): release channels, SemVer,
  public API guarantees, ABI limits, platform tiers, standards claims, reliability,
  deprecation, migration, and 1.0 exit criteria.
- [1.0 release checklist](RELEASE-CHECKLIST.md): evidence required for API,
  platform, standards, security, build integrity, performance, and publication.
- [Security policy](../SECURITY.md): vulnerability reporting, threat-model scope,
  review gates, incident handling, and supported-version policy.

This is documentation work only. No stable API guarantee is active, no security
audit has been completed by this change, and Orion remains pre-alpha.
