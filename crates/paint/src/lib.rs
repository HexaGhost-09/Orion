//! Display list generation and backend-abstracted rendering pipeline for Orion.
//!
//! ## Pipeline Separation
//! `dom` -> `css` -> `style` -> `layout` -> `paint::DisplayList` -> `paint::RenderBackend`
//!
//! ## What Can Currently Be Rendered
//! - Viewport canvas background and viewport clipping
//! - Solid and translucent box backgrounds (`FillRect`)
//! - Box borders (`DrawBorder`)
//! - Overflow clipping rectangles (`PushClip` / `PopClip`)
//! - Text draw command emission (`DrawText`), recorded by [`SoftwareBackend`]
//!
//! ## Currently Unsupported
//! - Hardware GPU backend (`wgpu` planned)
//! - Glyph shaping and rasterization (`rustybuzz` / `swash` planned)
//! - Rounded corners (`border-radius`), box shadows, gradients, images, and `z-index` stacking contexts

pub mod backend;
pub mod display_list;
pub mod painter;

pub use backend::{PixelBuffer, RecordedTextDraw, RenderBackend, SoftwareBackend};
pub use display_list::{DisplayCommand, DisplayList};
pub use painter::build_display_list;
