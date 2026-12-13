# Orion Engine Architecture

**Status:** Proposed architecture, pre-alpha implementation  
**Project:** Orion Engine  
**Repository:** https://github.com/HexaGhost-09/Orion  
**License target:** MPL-2.0

## 1. Vision

Orion is an independent, open-source, full browser engine written primarily in Rust. It is intended to power multiple browsers and embedded web experiences, not only the OR Browser.

The engine must remain independent of any particular browser UI. An application embeds Orion through documented public interfaces; Orion never imports or depends on OR Browser.

Orion is not a Chromium, Blink, WebKit, or Gecko fork. It may use focused third-party libraries for supporting capabilities such as TLS, font shaping, image decoding, GPU abstraction, and JavaScript execution. Its browser-engine architecture and core web-platform implementations are developed independently.

## 2. Design principles

1. Standards first: implement published web standards rather than inventing Orion-specific web behavior.
2. Modular ownership: each crate owns a clearly defined subsystem and test suite.
3. Embeddability: public engine APIs must not expose internal implementation details unnecessarily.
4. Platform independence: keep OS-specific code behind platform abstractions.
5. Security by design: treat web content as hostile and design process isolation, sandboxing, and IPC early.
6. Observable behavior: deterministic tests, diagnostics, tracing, and compatibility reporting.
7. Incremental delivery: never claim support for a standard feature without tests and documented limitations.
8. No browser UI dependency: browser shells are consumers of the engine.

## 3. Layered architecture

### Browser integration layer
- Embedding API
- Navigation and page lifecycle interfaces
- Host callbacks for permissions, downloads, and external protocols
- Developer inspection interfaces

### Web platform runtime
- HTML tokenizer and tree construction
- DOM, events, ranges, and mutation behavior
- CSS parsing, selectors, cascade, and computed values
- JavaScript runtime adapter
- Web IDL bindings and browser APIs
- Event loop and task/microtask scheduling

### Rendering pipeline
- Style resolution
- Layout tree construction
- Layout algorithms
- Display-list generation
- Painting
- Compositing
- GPU backend
- Text shaping and rasterization

### Browser services
- HTTP, HTTPS, Fetch, URL handling
- Cookies, cache, local storage, IndexedDB
- Images, audio, video, and media pipelines
- Fonts and graphics APIs
- Downloads and permissions

### Platform and security
- Windows, Linux, and macOS integration
- Process model and IPC
- Sandboxing and privilege boundaries
- Site/origin isolation
- Permission and policy enforcement

## 4. Rendering lifecycle

The intended high-level flow is:

1. Navigation obtains a response through the networking subsystem.
2. The HTML parser tokenizes input and performs tree construction.
3. DOM state is exposed to scripts through Web IDL bindings.
4. Stylesheets are parsed and participate in cascade and computed-style resolution.
5. The layout subsystem builds and updates layout objects.
6. Layout produces geometry and display items.
7. The paint subsystem produces drawing commands.
8. The compositor organizes layers and surfaces.
9. The GPU backend presents the result.
10. Script tasks, events, style changes, and DOM mutations schedule appropriate updates.

This is a conceptual flow. Real browser execution must coordinate parsing, scripts, stylesheets, loading, tasks, microtasks, layout invalidation, and painting according to the relevant standards.

## 5. Crate boundaries

| Crate | Ownership |
|---|---|
| core | Engine lifecycle, configuration, subsystem coordination |
| platform | Window-system and OS abstractions |
| html | HTML tokenizer and tree construction |
| dom | Document, nodes, mutation algorithms, events |
| css | CSS tokenizer, parser, selectors, values |
| style | Cascade, inheritance, computed styles |
| layout | Layout tree and layout algorithms |
| paint | Display lists and paint commands |
| compositor | Layers, surfaces, compositing |
| gpu | GPU backend and resource management |
| text | Font selection, shaping, glyph rasterization |
| javascript | Pluggable JavaScript engine adapter |
| webapi | Web IDL bindings and browser APIs |
| network | URL, HTTP, HTTPS, Fetch and networking |
| storage | Cookies, cache and web storage |
| media | Image, audio and video integration |
| security | Origins, permissions, policy and isolation |
| ipc | Typed inter-process communication |
| embed | Stable public embedding API |
| devtools | Inspection, diagnostics and debugging protocol |
| graphics | Image, SVG, Canvas, and media resource contracts |
| compositor | Layer tree, damage tracking, and compositing scene |
| security | Process roles, origin keys, and sandbox policy contracts |
| ipc | Versioned, bounded inter-process message envelopes |
| embed | Public host-facing engine facade |

The workspace now includes initial graphics, compositor, security, IPC, and embedding foundation crates. These provide documented and tested contracts, not completed GPU, media, sandbox, transport, or stable embedding implementations.

## 6. Dependency direction

- The shell depends on public embedding/core APIs.
- Core coordinates subsystems but should not absorb their implementation.
- DOM must not depend on the browser shell.
- HTML parsing may construct DOM data through a narrow interface.
- CSS parsing should not depend on layout or GPU code.
- Style resolution consumes DOM and CSS representations.
- Layout consumes computed styles and DOM-derived structure.
- Paint consumes layout output.
- Compositor and GPU consume paint/compositing output.
- Platform-specific code is isolated behind interfaces.
- Networking, storage, security, and IPC expose narrow services to the runtime.

Avoid cyclic crate dependencies. Shared data types should live in the smallest appropriate foundational crate.

## 7. Process architecture

The long-term design targets multiple processes:

- Browser process: embedder-facing lifecycle, navigation coordination, permissions.
- Renderer process: document, style, layout, script execution, and page rendering.
- Network process: network requests, TLS, cookies, and response policy.
- GPU process: graphics command execution and resource isolation.
- Utility processes: media decoding and other high-risk or expensive services.

The first prototype may run in one process for development simplicity. Interfaces must not assume that all subsystems will always share an address space. Cross-process communication must use validated, versioned messages and explicit capability boundaries.

## 8. Technology choices

| Area | Initial direction |
|---|---|
| Primary language | Rust |
| Build and package system | Cargo |
| GPU abstraction | wgpu evaluation |
| Windowing | winit for the development shell |
| JavaScript | Boa behind an Orion-owned adapter initially |
| TLS | rustls evaluation |
| HTTP | hyper evaluation |
| Font shaping | rustybuzz evaluation |
| Font rasterization | swash evaluation |
| Tests | Rust unit/integration tests and Web Platform Tests |

These are initial candidates, not permanent commitments. Each dependency requires license review, maintenance review, platform review, and a documented reason for adoption.

Using a JavaScript runtime does not provide the browser JavaScript environment automatically. Orion must implement Web IDL bindings, DOM integration, browser APIs, event-loop semantics, security policy, and compatibility behavior.

## 9. Embedding contract

The public embedding layer should eventually provide:
- Engine creation and configuration
- Page or browsing-context creation
- Navigation requests
- Lifecycle and load events
- Rendering surface integration
- Input event forwarding
- Permission and download callbacks
- Console and diagnostic events
- Resource and storage policy configuration
- Explicit shutdown and resource cleanup

Internal crates may evolve rapidly. Public embedding APIs require versioning, documentation, compatibility policy, and deprecation rules.

## 10. Security requirements

Orion is not suitable for general browsing until the following exist:
- Origin and site security model
- Correct same-origin policy enforcement
- Sandboxed renderer processes
- Network isolation and request policy
- Safe IPC validation
- Secure cookie and storage handling
- Content Security Policy support
- Permission controls
- Robust parser and decoder limits
- Fuzzing and security regression tests
- Dependency and supply-chain review

Do not execute untrusted web scripts or load arbitrary remote content in production until the relevant boundaries are implemented and reviewed.

## 11. Current implementation status

The current repository is a foundation scaffold:
- Engine identity and configuration API
- Minimal DOM-shaped node arena
- Deliberately incomplete HTML-like tokenizer/tree prototype
- Deliberately incomplete CSS declaration parser
- Command-line development shell

These prototypes are not standards-compliant implementations. They are not a browser and must not be advertised as web-compatible. The next work is to establish automated builds and tests, then replace prototypes with specification-driven implementations.
