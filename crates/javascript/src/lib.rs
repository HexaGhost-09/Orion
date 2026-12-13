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
//! - `Element` (`tagName`, `id`, `textContent` get/set, `getAttribute`, `setAttribute`)
//!   mutating the live Orion [`dom::Document`].
//! - Ordered execution of inline `<script>` elements and origin-checked external
//!   `<script src="...">` elements via [`network::ResourceLoader`].
//!
//! ## Currently Unsupported
//! - Event loop, `setTimeout`/`setInterval`, `Promise` microtask draining across host ticks, and `fetch`.
//! - DOM events (`addEventListener`), node creation/mutation (`createElement`, `appendChild`, `innerHTML`).
//! - Inline `element.style` manipulation, CSSOM, and `async`/`defer`/ES module scripts.

pub mod console;
pub mod dom_bindings;
pub mod runtime;
pub mod script_loader;

pub use runtime::{JsRuntime, JsRuntimeConfig, JsValueSummary};
pub use script_loader::{ScriptExecutionReport, ScriptSecurityPolicy};
