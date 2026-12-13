//! Deterministic text measurement and line-wrapping primitives.
//!
//! Because font shaping and glyph rasterization (`rustybuzz` / `swash`) are
//! planned for a later milestone, this module uses a deterministic
//! font-size-proportional glyph advance (`font_size_px * 0.6`) and line height
//! (`font_size_px * 1.2`).

use css::TextAlign;

use crate::box_model::Rect;

/// Approximate glyph advance factor relative to `font_size_px`.
pub const GLYPH_ADVANCE_FACTOR: f32 = 0.6;
/// Approximate line height factor relative to `font_size_px`.
pub const LINE_HEIGHT_FACTOR: f32 = 1.2;

/// A single laid-out line of text within an inline or text box.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    /// Text slice rendered on this line.
    pub text: String,
    /// Bounding rectangle of this line in CSS pixels.
    pub rect: Rect,
}

/// Measures the width of a string using deterministic font-size-proportional metrics.
#[must_use]
pub fn measure_text_width(text: &str, font_size_px: f32) -> f32 {
    let char_count = text.chars().count() as f32;
    char_count * font_size_px * GLYPH_ADVANCE_FACTOR
}

/// Computes the line height in CSS pixels for a given `font_size_px`.
#[must_use]
pub fn line_height(font_size_px: f32) -> f32 {
    (font_size_px * LINE_HEIGHT_FACTOR).max(1.0)
}

/// Wraps `text` into [`TextLine`]s within `max_width` starting at `(origin_x, origin_y)`.
///
/// Returns `(lines, total_width, total_height)`.
#[must_use]
pub fn layout_text_lines(
    text: &str,
    max_width: f32,
    font_size_px: f32,
    origin_x: f32,
    origin_y: f32,
    align: TextAlign,
) -> (Vec<TextLine>, f32, f32) {
    let lh = line_height(font_size_px);
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    if words.is_empty() {
        return (Vec::new(), 0.0, 0.0);
    }

    let effective_max = max_width.max(0.0);
    let mut lines_text: Vec<String> = Vec::new();
    let mut current_line = String::new();

    for word in words {
        if current_line.is_empty() {
            current_line.push_str(word);
            continue;
        }

        let candidate_len = current_line.chars().count() + 1 + word.chars().count();
        let candidate_width = (candidate_len as f32) * font_size_px * GLYPH_ADVANCE_FACTOR;
        if effective_max > 0.0 && candidate_width > effective_max {
            lines_text.push(std::mem::take(&mut current_line));
            current_line.push_str(word);
        } else {
            current_line.push(' ');
            current_line.push_str(word);
        }
    }

    if !current_line.is_empty() {
        lines_text.push(current_line);
    }

    let mut max_line_width = 0.0f32;
    let mut result_lines = Vec::with_capacity(lines_text.len());
    for (idx, line_str) in lines_text.into_iter().enumerate() {
        let width = measure_text_width(&line_str, font_size_px);
        max_line_width = max_line_width.max(width);
        let x_offset = if effective_max > width {
            match align {
                TextAlign::Center => (effective_max - width) * 0.5,
                TextAlign::Right | TextAlign::End => effective_max - width,
                TextAlign::Left | TextAlign::Start | TextAlign::Justify => 0.0,
            }
        } else {
            0.0
        };
        let y = origin_y + (idx as f32) * lh;
        result_lines.push(TextLine {
            text: line_str,
            rect: Rect::new(origin_x + x_offset, y, width, lh),
        });
    }

    let total_height = (result_lines.len() as f32) * lh;
    (result_lines, max_line_width, total_height)
}
