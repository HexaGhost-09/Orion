//! Computed style representation, initial values, inheritance, and unit resolution.

use css::{
    BorderStyle, BorderValue, Color, CssValue, Declaration, Display, Edges, FontFamily, FontSize,
    FontWeight, GenericFont, Length, LengthUnit, PropertyValue, Size, TextAlign,
};

/// Default root font size in CSS pixels (`16px`).
pub const INITIAL_FONT_SIZE_PX: f32 = 16.0;

/// Resolved box size in computed styles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ComputedSize {
    /// `auto`
    Auto,
    /// Resolved pixel length.
    Px(f32),
    /// Percentage (`0.0..=100.0`).
    Percent(f32),
}

/// Resolved border properties for an element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComputedBorder {
    /// Resolved border width in pixels.
    pub width_px: f32,
    /// Border line style.
    pub style: BorderStyle,
    /// Resolved border color.
    pub color: Color,
}

/// Fully resolved CSS properties for a single DOM element.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    /// `display`
    pub display: Display,
    /// `color` (inherited)
    pub color: Color,
    /// `background-color`
    pub background_color: Color,
    /// `width`
    pub width: ComputedSize,
    /// `height`
    pub height: ComputedSize,
    /// `margin` (`top`, `right`, `bottom`, `left`)
    pub margin: Edges<ComputedSize>,
    /// `padding` (`top`, `right`, `bottom`, `left`)
    pub padding: Edges<ComputedSize>,
    /// `border`
    pub border: ComputedBorder,
    /// Resolved `font-size` in pixels (inherited)
    pub font_size_px: f32,
    /// `font-family` list (inherited)
    pub font_family: Vec<FontFamily>,
    /// `font-weight` (inherited)
    pub font_weight: FontWeight,
    /// `text-align` (inherited)
    pub text_align: TextAlign,
}

impl Default for ComputedStyle {
    fn default() -> Self {
        Self::initial()
    }
}

impl ComputedStyle {
    /// Returns the CSS initial values for all supported properties.
    #[must_use]
    pub fn initial() -> Self {
        Self {
            display: Display::Inline,
            color: Color::BLACK,
            background_color: Color::TRANSPARENT,
            width: ComputedSize::Auto,
            height: ComputedSize::Auto,
            margin: Edges::uniform(ComputedSize::Px(0.0)),
            padding: Edges::uniform(ComputedSize::Px(0.0)),
            border: ComputedBorder {
                width_px: 0.0,
                style: BorderStyle::None,
                color: Color::BLACK,
            },
            font_size_px: INITIAL_FONT_SIZE_PX,
            font_family: vec![FontFamily::Generic(GenericFont::SansSerif)],
            font_weight: FontWeight::NORMAL,
            text_align: TextAlign::Start,
        }
    }

    /// Creates a baseline [`ComputedStyle`] for an element by inheriting
    /// inherited properties from `parent` and resetting non-inherited properties
    /// to their initial values.
    #[must_use]
    pub fn inherit_from(parent: Option<&Self>) -> Self {
        let mut style = Self::initial();
        if let Some(parent) = parent {
            style.color = parent.color;
            style.font_size_px = parent.font_size_px;
            style.font_family = parent.font_family.clone();
            style.font_weight = parent.font_weight;
            style.text_align = parent.text_align;
        }
        style
    }

    /// Applies a single cascaded [`Declaration`] to this [`ComputedStyle`].
    pub fn apply_declaration(
        &mut self,
        decl: &Declaration,
        parent: Option<&Self>,
        root_font_size_px: f32,
    ) {
        let initial = Self::initial();
        let parent_or_initial = parent.unwrap_or(&initial);

        match &decl.value {
            PropertyValue::Display(v) => {
                self.display = resolve_css_value(v, parent_or_initial.display, initial.display);
            }
            PropertyValue::Color(v) => {
                self.color = resolve_css_value(v, parent_or_initial.color, initial.color);
            }
            PropertyValue::BackgroundColor(v) => {
                self.background_color = resolve_css_value(
                    v,
                    parent_or_initial.background_color,
                    initial.background_color,
                );
            }
            PropertyValue::Width(v) => {
                self.width = match v {
                    CssValue::Specified(s) => {
                        resolve_size(*s, self.font_size_px, root_font_size_px)
                    }
                    CssValue::Inherit => parent_or_initial.width,
                    CssValue::Initial => initial.width,
                };
            }
            PropertyValue::Height(v) => {
                self.height = match v {
                    CssValue::Specified(s) => {
                        resolve_size(*s, self.font_size_px, root_font_size_px)
                    }
                    CssValue::Inherit => parent_or_initial.height,
                    CssValue::Initial => initial.height,
                };
            }
            PropertyValue::Margin(v) => {
                self.margin = match v {
                    CssValue::Specified(edges) => {
                        resolve_edges(*edges, self.font_size_px, root_font_size_px)
                    }
                    CssValue::Inherit => parent_or_initial.margin,
                    CssValue::Initial => initial.margin,
                };
            }
            PropertyValue::Padding(v) => {
                self.padding = match v {
                    CssValue::Specified(edges) => {
                        resolve_edges(*edges, self.font_size_px, root_font_size_px)
                    }
                    CssValue::Inherit => parent_or_initial.padding,
                    CssValue::Initial => initial.padding,
                };
            }
            PropertyValue::Border(v) => {
                self.border = match v {
                    CssValue::Specified(b) => {
                        resolve_border(*b, self.color, self.font_size_px, root_font_size_px)
                    }
                    CssValue::Inherit => parent_or_initial.border,
                    CssValue::Initial => initial.border,
                };
            }
            PropertyValue::FontSize(v) => {
                self.font_size_px = match v {
                    CssValue::Specified(fs) => {
                        resolve_font_size(*fs, parent_or_initial.font_size_px, root_font_size_px)
                    }
                    CssValue::Inherit => parent_or_initial.font_size_px,
                    CssValue::Initial => initial.font_size_px,
                };
            }
            PropertyValue::FontFamily(v) => {
                self.font_family = match v {
                    CssValue::Specified(list) => list.clone(),
                    CssValue::Inherit => parent_or_initial.font_family.clone(),
                    CssValue::Initial => initial.font_family,
                };
            }
            PropertyValue::FontWeight(v) => {
                self.font_weight =
                    resolve_css_value(v, parent_or_initial.font_weight, initial.font_weight);
            }
            PropertyValue::TextAlign(v) => {
                self.text_align =
                    resolve_css_value(v, parent_or_initial.text_align, initial.text_align);
            }
        }
    }
}

fn resolve_css_value<T: Copy>(val: &CssValue<T>, inherited: T, initial: T) -> T {
    match val {
        CssValue::Specified(v) => *v,
        CssValue::Inherit => inherited,
        CssValue::Initial => initial,
    }
}

fn resolve_length(len: Length, em_base_px: f32, rem_base_px: f32) -> f32 {
    match len.unit {
        LengthUnit::Px => len.value,
        LengthUnit::Em => len.value * em_base_px,
        LengthUnit::Rem => len.value * rem_base_px,
    }
}

fn resolve_size(size: Size, em_base_px: f32, rem_base_px: f32) -> ComputedSize {
    match size {
        Size::Auto => ComputedSize::Auto,
        Size::Length(len) => ComputedSize::Px(resolve_length(len, em_base_px, rem_base_px)),
        Size::Percentage(p) => ComputedSize::Percent(p),
    }
}

fn resolve_edges(edges: Edges<Size>, em_base_px: f32, rem_base_px: f32) -> Edges<ComputedSize> {
    Edges {
        top: resolve_size(edges.top, em_base_px, rem_base_px),
        right: resolve_size(edges.right, em_base_px, rem_base_px),
        bottom: resolve_size(edges.bottom, em_base_px, rem_base_px),
        left: resolve_size(edges.left, em_base_px, rem_base_px),
    }
}

fn resolve_border(
    border: BorderValue,
    current_color: Color,
    em_base_px: f32,
    rem_base_px: f32,
) -> ComputedBorder {
    ComputedBorder {
        width_px: resolve_length(border.width, em_base_px, rem_base_px),
        style: border.style,
        color: border.color.unwrap_or(current_color),
    }
}

fn resolve_font_size(fs: FontSize, parent_font_size_px: f32, root_font_size_px: f32) -> f32 {
    match fs {
        FontSize::Length(len) => resolve_length(len, parent_font_size_px, root_font_size_px),
        FontSize::Percentage(p) => (p / 100.0) * parent_font_size_px,
        FontSize::Small => 13.0,
        FontSize::Medium => 16.0,
        FontSize::Large => 18.0,
        FontSize::XLarge => 24.0,
        FontSize::XXLarge => 32.0,
    }
}
