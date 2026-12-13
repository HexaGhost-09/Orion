//! Structured CSS property names and typed values.

use std::fmt;

/// CSS `display` property value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Display {
    /// `block`
    Block,
    /// `inline`
    Inline,
    /// `inline-block`
    InlineBlock,
    /// `flex`
    Flex,
    /// `grid`
    Grid,
    /// `none`
    None,
}

/// RGBA color with 8-bit channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
    /// Alpha channel (`0..=255`, where `255` is fully opaque).
    pub a: u8,
}

impl Color {
    /// Solid black (`#000000`).
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Solid white (`#ffffff`).
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Fully transparent (`rgba(0, 0, 0, 0)`).
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// Creates an opaque RGBA color.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates an RGBA color with explicit alpha.
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Parses a `#rgb`, `#rrggbb`, `#rgba`, or `#rrggbbaa` hex string (without `#`).
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        let bytes = hex.as_bytes();
        match bytes.len() {
            3 => {
                let r = hex_nibble(bytes[0])? * 17;
                let g = hex_nibble(bytes[1])? * 17;
                let b = hex_nibble(bytes[2])? * 17;
                Some(Self::rgb(r, g, b))
            }
            4 => {
                let r = hex_nibble(bytes[0])? * 17;
                let g = hex_nibble(bytes[1])? * 17;
                let b = hex_nibble(bytes[2])? * 17;
                let a = hex_nibble(bytes[3])? * 17;
                Some(Self::rgba(r, g, b, a))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Self::rgba(r, g, b, a))
            }
            _ => None,
        }
    }

    /// Looks up a standard CSS named color (ASCII case-insensitive).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "transparent" => Some(Self::TRANSPARENT),
            "black" => Some(Self::rgb(0, 0, 0)),
            "white" => Some(Self::rgb(255, 255, 255)),
            "red" => Some(Self::rgb(255, 0, 0)),
            "green" => Some(Self::rgb(0, 128, 0)),
            "blue" => Some(Self::rgb(0, 0, 255)),
            "yellow" => Some(Self::rgb(255, 255, 0)),
            "cyan" | "aqua" => Some(Self::rgb(0, 255, 255)),
            "magenta" | "fuchsia" => Some(Self::rgb(255, 0, 255)),
            "gray" | "grey" => Some(Self::rgb(128, 128, 128)),
            "silver" => Some(Self::rgb(192, 192, 192)),
            "maroon" => Some(Self::rgb(128, 0, 0)),
            "olive" => Some(Self::rgb(128, 128, 0)),
            "lime" => Some(Self::rgb(0, 255, 0)),
            "teal" => Some(Self::rgb(0, 128, 128)),
            "navy" => Some(Self::rgb(0, 0, 128)),
            "purple" => Some(Self::rgb(128, 0, 128)),
            "orange" => Some(Self::rgb(255, 165, 0)),
            "rebeccapurple" => Some(Self::rgb(102, 51, 153)),
            _ => None,
        }
    }
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Supported CSS length units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LengthUnit {
    /// Pixels (`px`).
    Px,
    /// Relative to element font size (`em`).
    Em,
    /// Relative to root element font size (`rem`).
    Rem,
}

/// Numeric length with unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Length {
    /// Numeric magnitude.
    pub value: f32,
    /// Unit of measurement.
    pub unit: LengthUnit,
}

impl Length {
    /// Creates a pixel length (`px`).
    #[must_use]
    pub const fn px(value: f32) -> Self {
        Self {
            value,
            unit: LengthUnit::Px,
        }
    }

    /// Creates an `em` length.
    #[must_use]
    pub const fn em(value: f32) -> Self {
        Self {
            value,
            unit: LengthUnit::Em,
        }
    }

    /// Creates a `rem` length.
    #[must_use]
    pub const fn rem(value: f32) -> Self {
        Self {
            value,
            unit: LengthUnit::Rem,
        }
    }
}

/// Length, percentage, or `auto` keyword for box sizing and margins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// `auto`
    Auto,
    /// Explicit length.
    Length(Length),
    /// Percentage (`0.0..=100.0`).
    Percentage(f32),
}

/// Four-sided box edge values (`top`, `right`, `bottom`, `left`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edges<T> {
    /// Top edge.
    pub top: T,
    /// Right edge.
    pub right: T,
    /// Bottom edge.
    pub bottom: T,
    /// Left edge.
    pub left: T,
}

impl<T: Copy> Edges<T> {
    /// Creates uniform edges for all four sides.
    #[must_use]
    pub const fn uniform(value: T) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Expands 1 to 4 CSS box shorthand values into `(top, right, bottom, left)`.
    #[must_use]
    pub fn from_shorthand(values: &[T]) -> Option<Self> {
        match values {
            [all] => Some(Self::uniform(*all)),
            [vert, horiz] => Some(Self {
                top: *vert,
                right: *horiz,
                bottom: *vert,
                left: *horiz,
            }),
            [top, horiz, bottom] => Some(Self {
                top: *top,
                right: *horiz,
                bottom: *bottom,
                left: *horiz,
            }),
            [top, right, bottom, left] => Some(Self {
                top: *top,
                right: *right,
                bottom: *bottom,
                left: *left,
            }),
            _ => None,
        }
    }
}

/// CSS border line style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BorderStyle {
    /// `none`
    None,
    /// `solid`
    Solid,
    /// `dashed`
    Dashed,
    /// `dotted`
    Dotted,
    /// `double`
    Double,
}

/// Structured `border` shorthand value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderValue {
    /// Border width.
    pub width: Length,
    /// Border line style.
    pub style: BorderStyle,
    /// Optional border color (`None` defaults to element `color` during computation).
    pub color: Option<Color>,
}

/// Specified `font-size` value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FontSize {
    /// Absolute or relative length.
    Length(Length),
    /// Percentage relative to parent font size.
    Percentage(f32),
    /// `medium` (16px).
    Medium,
    /// `small` (13px).
    Small,
    /// `large` (18px).
    Large,
    /// `x-large` (24px).
    XLarge,
    /// `xx-large` (32px).
    XXLarge,
}

/// A single entry in a `font-family` list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// Standard generic family (`serif`, `sans-serif`, `monospace`, `cursive`, `fantasy`).
    Generic(GenericFont),
    /// Named font family (for example `"Segoe UI"`, `Arial`).
    Named(String),
}

/// CSS generic font family keywords.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GenericFont {
    /// `serif`
    Serif,
    /// `sans-serif`
    SansSerif,
    /// `monospace`
    Monospace,
    /// `cursive`
    Cursive,
    /// `fantasy`
    Fantasy,
}

/// CSS `font-weight` value (`100..=1000`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontWeight(pub u16);

impl FontWeight {
    /// Normal weight (`400`).
    pub const NORMAL: Self = Self(400);
    /// Bold weight (`700`).
    pub const BOLD: Self = Self(700);
}

/// CSS `text-align` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// `left`
    Left,
    /// `right`
    Right,
    /// `center`
    Center,
    /// `justify`
    Justify,
    /// `start`
    Start,
    /// `end`
    End,
}

/// Supported CSS property identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Property {
    /// `display`
    Display,
    /// `color`
    Color,
    /// `background-color`
    BackgroundColor,
    /// `width`
    Width,
    /// `height`
    Height,
    /// `margin`
    Margin,
    /// `padding`
    Padding,
    /// `border`
    Border,
    /// `font-size`
    FontSize,
    /// `font-family`
    FontFamily,
    /// `font-weight`
    FontWeight,
    /// `text-align`
    TextAlign,
}

impl Property {
    /// Parses a property name (ASCII case-insensitive).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "display" => Some(Self::Display),
            "color" => Some(Self::Color),
            "background-color" => Some(Self::BackgroundColor),
            "width" => Some(Self::Width),
            "height" => Some(Self::Height),
            "margin" => Some(Self::Margin),
            "padding" => Some(Self::Padding),
            "border" => Some(Self::Border),
            "font-size" => Some(Self::FontSize),
            "font-family" => Some(Self::FontFamily),
            "font-weight" => Some(Self::FontWeight),
            "text-align" => Some(Self::TextAlign),
            _ => None,
        }
    }

    /// Returns the canonical lowercase CSS property name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Display => "display",
            Self::Color => "color",
            Self::BackgroundColor => "background-color",
            Self::Width => "width",
            Self::Height => "height",
            Self::Margin => "margin",
            Self::Padding => "padding",
            Self::Border => "border",
            Self::FontSize => "font-size",
            Self::FontFamily => "font-family",
            Self::FontWeight => "font-weight",
            Self::TextAlign => "text-align",
        }
    }

    /// Returns `true` if this property inherits by default according to CSS.
    #[must_use]
    pub const fn is_inherited(self) -> bool {
        matches!(
            self,
            Self::Color | Self::FontSize | Self::FontFamily | Self::FontWeight | Self::TextAlign
        )
    }
}

impl fmt::Display for Property {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Wrapper for CSS-wide keywords (`inherit`, `initial`) vs. a specified value.
#[derive(Debug, Clone, PartialEq)]
pub enum CssValue<T> {
    /// Explicit property value.
    Specified(T),
    /// `inherit` keyword.
    Inherit,
    /// `initial` keyword.
    Initial,
}

/// Structured value for a supported CSS property.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    /// `display`
    Display(CssValue<Display>),
    /// `color`
    Color(CssValue<Color>),
    /// `background-color`
    BackgroundColor(CssValue<Color>),
    /// `width`
    Width(CssValue<Size>),
    /// `height`
    Height(CssValue<Size>),
    /// `margin`
    Margin(CssValue<Edges<Size>>),
    /// `padding`
    Padding(CssValue<Edges<Size>>),
    /// `border`
    Border(CssValue<BorderValue>),
    /// `font-size`
    FontSize(CssValue<FontSize>),
    /// `font-family`
    FontFamily(CssValue<Vec<FontFamily>>),
    /// `font-weight`
    FontWeight(CssValue<FontWeight>),
    /// `text-align`
    TextAlign(CssValue<TextAlign>),
}
