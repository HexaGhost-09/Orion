//! Rust-native JavaScript execution subsystem for Orion, backed by Boa.
//!
//! All Boa engine types are encapsulated inside this crate so that the rest of
//! Orion interacts only with [`JsRuntime`], [`JsRuntimeConfig`],
//! [`JsValueSummary`], [`ScriptSecurityPolicy`], and [`ScriptExecutionReport`].
//!
//! ## Supported Subset
//! - Isolated ECMAScript execution contexts with loop, recursion, and stack limits.
//! - `console.log`, `console.info`, `console.warn`, and `console.error` routed to [`logging::Logger`].
//! - `window` global alias and `document` (`documentElement`, `body`, `getElementById`,
//!   `querySelector`, `querySelectorAll`).
//! - `Element` (`tagName`, `id`, `textContent` get/set, `getAttribute`, `setAttribute`,
//!   `addEventListener`, `removeEventListener`, `dispatchEvent`) mutating the live Orion [`dom::Document`].
//! - DOM `Event` (`type`, `target`, `currentTarget`, `eventPhase`, `bubbles`, `cancelable`,
//!   `defaultPrevented`, `preventDefault()`, `stopPropagation()`, `stopImmediatePropagation()`)
//!   with capture, target, and bubble propagation across `window`, `document`, and elements.
//! - Ordered execution of inline `<script>` elements and origin-checked external
//!   `<script src="...">` elements via [`network::ResourceLoader`].
//!
//! ## Currently Unsupported
//! - Non-blocking timer scheduling through `setTimeout`/`clearTimeout` and
//!   `setInterval`/`clearInterval`, with Boa Promise-job checkpoints.
//! - Host-driven event-loop polling; full HTML event-loop conformance is deferred.
//! - Node creation/mutation (`createElement`, `appendChild`, `innerHTML`).
//! - Keyboard/pointer browser UI input events and `async`/`defer`/ES module scripts.

pub mod console;
pub mod dom_bindings;
pub mod events;
pub mod runtime;
pub mod scheduler;
pub mod script_loader;

pub use runtime::{
    EventLoopReport, JsRuntime, JsRuntimeConfig, JsValueSummary, MAX_TASKS_PER_POLL,
};
pub use script_loader::{ScriptExecutionReport, ScriptSecurityPolicy};
