//! Rendering backend interface and initial software RGBA8 rasterizer.
//!
//! ## Backend Evaluation & Trade-Offs
//! - **wgpu (long-term GPU target):** Cross-platform (DirectX 12 on Windows,
//!   Vulkan on Linux, Metal on macOS) with WebGPU-aligned shaders and strong
//!   ecosystem support, at the cost of larger compile/dependency footprint and
//!   GPU device setup.
//! - **tiny-skia / vello:** High-quality CPU or compute-shader 2D vector
//!   rasterization, good for paths and anti-aliasing, with extra dependency
//!   surface.
//! - **`SoftwareBackend` (initial foundation):** Zero-dependency RGBA8 CPU
//!   rasterizer implementing [`RenderBackend`]. Ideal for deterministic
//!   headless tests and validating display lists, clipping, backgrounds, and
//!   borders before introducing GPU/font-rasterization crates.

use css::Color;
use error::{ErrorKind, OrionError, Result};
use layout::{Rect, Viewport};

use crate::display_list::{DisplayCommand, DisplayList};

/// RGBA8 pixel buffer produced by [`RenderBackend::render`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelBuffer {
    /// Buffer width in pixels.
    pub width: u32,
    /// Buffer height in pixels.
    pub height: u32,
    /// Row-major RGBA8 pixel bytes (`width * height * 4`).
    pub data: Vec<u8>,
}

impl PixelBuffer {
    /// Creates a new zero-initialized [`PixelBuffer`].
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        Self {
            width,
            height,
            data: vec![0; len],
        }
    }

    /// Reads the [`Color`] at `(x, y)`, or `None` if out of bounds.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Some(Color::rgba(
            self.data[idx],
            self.data[idx + 1],
            self.data[idx + 2],
            self.data[idx + 3],
        ))
    }

    fn blend_pixel(&mut self, x: u32, y: u32, color: Color) {
        if x >= self.width || y >= self.height || color.a == 0 {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        if color.a == 255 {
            self.data[idx] = color.r;
            self.data[idx + 1] = color.g;
            self.data[idx + 2] = color.b;
            self.data[idx + 3] = 255;
            return;
        }

        let src_a = f32::from(color.a) / 255.0;
        let inv_a = 1.0 - src_a;
        self.data[idx] =
            (f32::from(color.r) * src_a + f32::from(self.data[idx]) * inv_a).round() as u8;
        self.data[idx + 1] =
            (f32::from(color.g) * src_a + f32::from(self.data[idx + 1]) * inv_a).round() as u8;
        self.data[idx + 2] =
            (f32::from(color.b) * src_a + f32::from(self.data[idx + 2]) * inv_a).round() as u8;
        self.data[idx + 3] =
            (255.0 * (src_a + (f32::from(self.data[idx + 3]) / 255.0) * inv_a)).round() as u8;
    }
}

/// Text command recorded by [`SoftwareBackend`] after clip-stack filtering.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedTextDraw {
    /// Text string.
    pub text: String,
    /// Clipped target rectangle.
    pub rect: Rect,
    /// Foreground color.
    pub color: Color,
    /// Font size in CSS pixels.
    pub font_size_px: f32,
}

/// Abstract 2D rendering backend interface.
pub trait RenderBackend {
    /// Human-readable backend identifier.
    fn name(&self) -> &'static str;

    /// Executes `display_list` for `viewport` and returns the rendered [`PixelBuffer`].
    fn render(&mut self, display_list: &DisplayList, viewport: Viewport) -> Result<PixelBuffer>;
}

#[derive(Debug, Clone, Copy)]
struct IntRect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl IntRect {
    fn from_rect(rect: Rect) -> Self {
        Self {
            x0: rect.x.floor() as i32,
            y0: rect.y.floor() as i32,
            x1: rect.right().ceil() as i32,
            y1: rect.bottom().ceil() as i32,
        }
    }

    fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    const fn is_empty(self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
}

/// Deterministic CPU RGBA8 software backend implementing [`RenderBackend`].
///
/// Rasterizes `FillRect`, `DrawBorder`, and `PushClip`/`PopClip` into a
/// [`PixelBuffer`], and records clipped `DrawText` commands for inspection
/// until glyph rasterization (`rustybuzz`/`swash`) is integrated.
#[derive(Debug, Default)]
pub struct SoftwareBackend {
    recorded_text: Vec<RecordedTextDraw>,
}

impl SoftwareBackend {
    /// Creates a new [`SoftwareBackend`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the `DrawText` commands that survived clipping during the last `render()`.
    #[must_use]
    pub fn recorded_text(&self) -> &[RecordedTextDraw] {
        &self.recorded_text
    }
}

impl RenderBackend for SoftwareBackend {
    fn name(&self) -> &'static str {
        "software-rgba8"
    }

    fn render(&mut self, display_list: &DisplayList, viewport: Viewport) -> Result<PixelBuffer> {
        if !viewport.width.is_finite()
            || !viewport.height.is_finite()
            || viewport.width < 0.0
            || viewport.height < 0.0
        {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_PAINT_INVALID_VIEWPORT",
                "viewport dimensions must be finite and non-negative",
            ));
        }

        let width = viewport.width.ceil() as u32;
        let height = viewport.height.ceil() as u32;
        if width > 16_384 || height > 16_384 {
            return Err(OrionError::new(
                ErrorKind::Internal,
                "ORION_PAINT_VIEWPORT_TOO_LARGE",
                "viewport dimensions exceed maximum software buffer limit (16384x16384)",
            ));
        }
        let mut buffer = PixelBuffer::new(width, height);
        self.recorded_text.clear();

        let root_clip = IntRect {
            x0: 0,
            y0: 0,
            x1: width as i32,
            y1: height as i32,
        };
        let mut clip_stack = vec![root_clip];

        for cmd in display_list.commands() {
            let active_clip = clip_stack.last().copied().unwrap_or(root_clip);
            match cmd {
                DisplayCommand::PushClip { rect } => {
                    let next = active_clip.intersect(IntRect::from_rect(*rect));
                    clip_stack.push(next);
                }
                DisplayCommand::PopClip => {
                    if clip_stack.len() <= 1 {
                        return Err(OrionError::new(
                            ErrorKind::Internal,
                            "ORION_PAINT_UNBALANCED_CLIP",
                            "PopClip encountered with empty clip stack",
                        ));
                    }
                    clip_stack.pop();
                }
                DisplayCommand::FillRect { rect, color } => {
                    fill_rect_clipped(&mut buffer, *rect, *color, active_clip);
                }
                DisplayCommand::DrawBorder {
                    rect,
                    widths,
                    style: _,
                    color,
                } => {
                    // Top
                    fill_rect_clipped(
                        &mut buffer,
                        Rect::new(rect.x, rect.y, rect.width, widths.top),
                        *color,
                        active_clip,
                    );
                    // Bottom
                    fill_rect_clipped(
                        &mut buffer,
                        Rect::new(
                            rect.x,
                            rect.bottom() - widths.bottom,
                            rect.width,
                            widths.bottom,
                        ),
                        *color,
                        active_clip,
                    );
                    // Left (trimmed vertically to avoid double-blending corners)
                    let inner_h = (rect.height - widths.top - widths.bottom).max(0.0);
                    fill_rect_clipped(
                        &mut buffer,
                        Rect::new(rect.x, rect.y + widths.top, widths.left, inner_h),
                        *color,
                        active_clip,
                    );
                    // Right (trimmed vertically to avoid double-blending corners)
                    fill_rect_clipped(
                        &mut buffer,
                        Rect::new(
                            rect.right() - widths.right,
                            rect.y + widths.top,
                            widths.right,
                            inner_h,
                        ),
                        *color,
                        active_clip,
                    );
                }
                DisplayCommand::DrawText {
                    text,
                    rect,
                    color,
                    font_size_px,
                } => {
                    let text_clip = active_clip.intersect(IntRect::from_rect(*rect));
                    if !text_clip.is_empty() {
                        self.recorded_text.push(RecordedTextDraw {
                            text: text.clone(),
                            rect: *rect,
                            color: *color,
                            font_size_px: *font_size_px,
                        });
                    }
                }
            }
        }

        Ok(buffer)
    }
}

fn fill_rect_clipped(buffer: &mut PixelBuffer, rect: Rect, color: Color, clip: IntRect) {
    let bounds = IntRect::from_rect(rect).intersect(clip);
    if bounds.is_empty() {
        return;
    }

    for y in bounds.y0..bounds.y1 {
        for x in bounds.x0..bounds.x1 {
            if x >= 0 && y >= 0 {
                buffer.blend_pixel(x as u32, y as u32, color);
            }
        }
    }
}
