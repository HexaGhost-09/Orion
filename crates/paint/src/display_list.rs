//! Display list commands produced from a laid-out [`LayoutTree`](layout::LayoutTree).

use css::{BorderStyle, Color};
use layout::{EdgeSizes, Rect};

/// A single backend-independent drawing or state command.
#[derive(Debug, Clone, PartialEq)]
pub enum DisplayCommand {
    /// Fills an axis-aligned rectangle with a solid or translucent color.
    FillRect {
        /// Target rectangle in viewport CSS pixels.
        rect: Rect,
        /// Fill color.
        color: Color,
    },
    /// Draws a box border around `rect`.
    DrawBorder {
        /// Outer border-box rectangle in viewport CSS pixels.
        rect: Rect,
        /// Edge thicknesses in CSS pixels.
        widths: EdgeSizes,
        /// Border line style.
        style: BorderStyle,
        /// Border color.
        color: Color,
    },
    /// Draws a single line of text within `rect`.
    DrawText {
        /// Text string to render.
        text: String,
        /// Line bounding box in viewport CSS pixels.
        rect: Rect,
        /// Foreground text color.
        color: Color,
        /// Font size in CSS pixels.
        font_size_px: f32,
    },
    /// Pushes a clipping rectangle onto the backend clip stack.
    PushClip {
        /// Clipping rectangle in viewport CSS pixels.
        rect: Rect,
    },
    /// Pops the most recently pushed clipping rectangle.
    PopClip,
}

/// Ordered sequence of [`DisplayCommand`]s ready for a [`RenderBackend`](crate::RenderBackend).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DisplayList {
    commands: Vec<DisplayCommand>,
}

impl DisplayList {
    /// Creates an empty [`DisplayList`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a [`DisplayCommand`] to the display list.
    pub fn push(&mut self, command: DisplayCommand) {
        self.commands.push(command);
    }

    /// Returns a slice of all [`DisplayCommand`]s in painting order.
    #[must_use]
    pub fn commands(&self) -> &[DisplayCommand] {
        &self.commands
    }

    /// Returns `true` if the display list contains no commands.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Returns the number of commands in the display list.
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }
}
