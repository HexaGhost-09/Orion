//! CSS stylesheet and declaration parser with error recovery.

use crate::selector::{parse_selector_list, SelectorList};
use crate::tokenizer::{tokenize, CssToken};
use crate::value::{
    BorderStyle, BorderValue, Color, CssValue, Display, Edges, FontFamily, FontSize, FontWeight,
    GenericFont, Length, LengthUnit, Property, PropertyValue, Size, TextAlign,
};

/// A single parsed CSS declaration (`property: value [!important]`).
#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    /// Recognized CSS property.
    pub property: Property,
    /// Structured property value.
    pub value: PropertyValue,
    /// Whether `!important` was specified.
    pub important: bool,
}

/// A single CSS style rule (`selectors { declarations }`).
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRule {
    /// Parsed selector list.
    pub selectors: SelectorList,
    /// Valid declarations inside the rule block.
    pub declarations: Vec<Declaration>,
}

/// A parsed CSS stylesheet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stylesheet {
    /// Style rules in source order.
    pub rules: Vec<StyleRule>,
}

/// Diagnostic error recorded during CSS parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CssParseError {
    /// Human-readable description of the skipped rule or declaration.
    pub message: String,
}

impl CssParseError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Result of parsing a CSS stylesheet along with any non-fatal parse errors.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CssParseResult {
    /// Parsed [`Stylesheet`].
    pub stylesheet: Stylesheet,
    /// Non-fatal recovery diagnostics.
    pub errors: Vec<CssParseError>,
}

/// Parses a CSS stylesheet string, recovering from invalid rules and declarations.
#[must_use]
pub fn parse_stylesheet(input: &str) -> Stylesheet {
    parse_stylesheet_with_errors(input).stylesheet
}

/// Parses a CSS stylesheet string and returns both the [`Stylesheet`] and any
/// [`CssParseError`] recovery diagnostics.
#[must_use]
pub fn parse_stylesheet_with_errors(input: &str) -> CssParseResult {
    let tokens = tokenize(input);
    let mut rules = Vec::new();
    let mut errors = Vec::new();
    let mut pos = 0;

    while pos < tokens.len() {
        while matches!(tokens.get(pos), Some(CssToken::Whitespace)) {
            pos += 1;
        }
        if pos >= tokens.len() {
            break;
        }

        // Skip unsupported at-rules cleanly.
        if matches!(tokens.get(pos), Some(CssToken::Delim('@'))) {
            errors.push(CssParseError::new("at-rules are not supported yet"));
            pos = skip_at_rule(&tokens, pos);
            continue;
        }

        let prelude_start = pos;
        while pos < tokens.len()
            && !matches!(tokens[pos], CssToken::LeftBrace | CssToken::RightBrace)
        {
            pos += 1;
        }

        if pos >= tokens.len() || matches!(tokens[pos], CssToken::RightBrace) {
            errors.push(CssParseError::new("unexpected EOF or `}` in rule prelude"));
            if pos < tokens.len() {
                pos += 1;
            }
            continue;
        }

        let prelude = &tokens[prelude_start..pos];
        pos += 1; // consume `{`

        let block_start = pos;
        let mut depth = 1usize;
        while pos < tokens.len() && depth > 0 {
            match tokens[pos] {
                CssToken::LeftBrace => depth += 1,
                CssToken::RightBrace => depth -= 1,
                _ => {}
            }
            if depth > 0 {
                pos += 1;
            }
        }
        let block_tokens = &tokens[block_start..pos];
        if matches!(tokens.get(pos), Some(CssToken::RightBrace)) {
            pos += 1;
        }

        let Some(selectors) = parse_selector_list(prelude) else {
            errors.push(CssParseError::new("invalid selector list; rule skipped"));
            continue;
        };

        let declarations = parse_declaration_block(block_tokens, &mut errors);
        rules.push(StyleRule {
            selectors,
            declarations,
        });
    }

    CssParseResult {
        stylesheet: Stylesheet { rules },
        errors,
    }
}

/// Parses a standalone declaration block (for example an inline `style` attribute),
/// recovering from invalid declarations.
#[must_use]
pub fn parse_declarations(input: &str) -> Vec<Declaration> {
    let tokens = tokenize(input);
    let mut errors = Vec::new();
    parse_declaration_block(&tokens, &mut errors)
}

fn skip_at_rule(tokens: &[CssToken], mut pos: usize) -> usize {
    while pos < tokens.len() {
        match tokens[pos] {
            CssToken::Semicolon => return pos + 1,
            CssToken::LeftBrace => {
                pos += 1;
                let mut depth = 1usize;
                while pos < tokens.len() && depth > 0 {
                    match tokens[pos] {
                        CssToken::LeftBrace => depth += 1,
                        CssToken::RightBrace => depth -= 1,
                        _ => {}
                    }
                    pos += 1;
                }
                return pos;
            }
            _ => pos += 1,
        }
    }
    pos
}

fn parse_declaration_block(
    tokens: &[CssToken],
    errors: &mut Vec<CssParseError>,
) -> Vec<Declaration> {
    let mut declarations = Vec::new();

    for chunk in tokens.split(|t| matches!(t, CssToken::Semicolon)) {
        let trimmed = trim_ws(chunk);
        if trimmed.is_empty() {
            continue;
        }

        let Some(colon_idx) = trimmed.iter().position(|t| matches!(t, CssToken::Colon)) else {
            errors.push(CssParseError::new("declaration missing `:`"));
            continue;
        };

        let prop_tokens = trim_ws(&trimmed[..colon_idx]);
        let val_tokens = trim_ws(&trimmed[colon_idx + 1..]);

        let [CssToken::Ident(prop_name)] = prop_tokens else {
            errors.push(CssParseError::new("invalid property name in declaration"));
            continue;
        };

        let Some(property) = Property::from_name(prop_name) else {
            errors.push(CssParseError::new(format!(
                "unsupported property `{prop_name}`"
            )));
            continue;
        };

        let (value_slice, important) = strip_important(val_tokens);
        if value_slice.is_empty() {
            errors.push(CssParseError::new(format!(
                "empty value for property `{property}`"
            )));
            continue;
        }

        match parse_property_value(property, value_slice) {
            Some(value) => declarations.push(Declaration {
                property,
                value,
                important,
            }),
            None => errors.push(CssParseError::new(format!(
                "invalid value for property `{property}`"
            ))),
        }
    }

    declarations
}

fn strip_important(tokens: &[CssToken]) -> (&[CssToken], bool) {
    let trimmed = trim_ws(tokens);
    let non_ws: Vec<usize> = trimmed
        .iter()
        .enumerate()
        .filter_map(|(i, t)| (!matches!(t, CssToken::Whitespace)).then_some(i))
        .collect();

    if non_ws.len() >= 2 {
        let bang_idx = non_ws[non_ws.len() - 2];
        let ident_idx = non_ws[non_ws.len() - 1];
        if matches!(trimmed[bang_idx], CssToken::Delim('!'))
            && matches!(&trimmed[ident_idx], CssToken::Ident(s) if s.eq_ignore_ascii_case("important"))
        {
            return (trim_ws(&trimmed[..bang_idx]), true);
        }
    }

    (trimmed, false)
}

fn parse_property_value(property: Property, tokens: &[CssToken]) -> Option<PropertyValue> {
    if let [CssToken::Ident(kw)] = tokens {
        if kw.eq_ignore_ascii_case("inherit") {
            return Some(wrap_inherit(property));
        }
        if kw.eq_ignore_ascii_case("initial") {
            return Some(wrap_initial(property));
        }
    }

    match property {
        Property::Display => {
            parse_display(tokens).map(|v| PropertyValue::Display(CssValue::Specified(v)))
        }
        Property::Color => {
            parse_color(tokens).map(|v| PropertyValue::Color(CssValue::Specified(v)))
        }
        Property::BackgroundColor => {
            parse_color(tokens).map(|v| PropertyValue::BackgroundColor(CssValue::Specified(v)))
        }
        Property::Width => parse_size(tokens).map(|v| PropertyValue::Width(CssValue::Specified(v))),
        Property::Height => {
            parse_size(tokens).map(|v| PropertyValue::Height(CssValue::Specified(v)))
        }
        Property::Margin => {
            parse_edges(tokens, true).map(|v| PropertyValue::Margin(CssValue::Specified(v)))
        }
        Property::Padding => {
            parse_edges(tokens, false).map(|v| PropertyValue::Padding(CssValue::Specified(v)))
        }
        Property::Border => {
            parse_border(tokens).map(|v| PropertyValue::Border(CssValue::Specified(v)))
        }
        Property::FontSize => {
            parse_font_size(tokens).map(|v| PropertyValue::FontSize(CssValue::Specified(v)))
        }
        Property::FontFamily => {
            parse_font_family(tokens).map(|v| PropertyValue::FontFamily(CssValue::Specified(v)))
        }
        Property::FontWeight => {
            parse_font_weight(tokens).map(|v| PropertyValue::FontWeight(CssValue::Specified(v)))
        }
        Property::TextAlign => {
            parse_text_align(tokens).map(|v| PropertyValue::TextAlign(CssValue::Specified(v)))
        }
    }
}

fn wrap_inherit(property: Property) -> PropertyValue {
    match property {
        Property::Display => PropertyValue::Display(CssValue::Inherit),
        Property::Color => PropertyValue::Color(CssValue::Inherit),
        Property::BackgroundColor => PropertyValue::BackgroundColor(CssValue::Inherit),
        Property::Width => PropertyValue::Width(CssValue::Inherit),
        Property::Height => PropertyValue::Height(CssValue::Inherit),
        Property::Margin => PropertyValue::Margin(CssValue::Inherit),
        Property::Padding => PropertyValue::Padding(CssValue::Inherit),
        Property::Border => PropertyValue::Border(CssValue::Inherit),
        Property::FontSize => PropertyValue::FontSize(CssValue::Inherit),
        Property::FontFamily => PropertyValue::FontFamily(CssValue::Inherit),
        Property::FontWeight => PropertyValue::FontWeight(CssValue::Inherit),
        Property::TextAlign => PropertyValue::TextAlign(CssValue::Inherit),
    }
}

fn wrap_initial(property: Property) -> PropertyValue {
    match property {
        Property::Display => PropertyValue::Display(CssValue::Initial),
        Property::Color => PropertyValue::Color(CssValue::Initial),
        Property::BackgroundColor => PropertyValue::BackgroundColor(CssValue::Initial),
        Property::Width => PropertyValue::Width(CssValue::Initial),
        Property::Height => PropertyValue::Height(CssValue::Initial),
        Property::Margin => PropertyValue::Margin(CssValue::Initial),
        Property::Padding => PropertyValue::Padding(CssValue::Initial),
        Property::Border => PropertyValue::Border(CssValue::Initial),
        Property::FontSize => PropertyValue::FontSize(CssValue::Initial),
        Property::FontFamily => PropertyValue::FontFamily(CssValue::Initial),
        Property::FontWeight => PropertyValue::FontWeight(CssValue::Initial),
        Property::TextAlign => PropertyValue::TextAlign(CssValue::Initial),
    }
}

fn parse_display(tokens: &[CssToken]) -> Option<Display> {
    let [CssToken::Ident(kw)] = tokens else {
        return None;
    };
    match kw.to_ascii_lowercase().as_str() {
        "block" => Some(Display::Block),
        "inline" => Some(Display::Inline),
        "inline-block" => Some(Display::InlineBlock),
        "flex" => Some(Display::Flex),
        "grid" => Some(Display::Grid),
        "none" => Some(Display::None),
        _ => None,
    }
}

fn parse_color(tokens: &[CssToken]) -> Option<Color> {
    match tokens {
        [CssToken::Hash(hex)] => Color::from_hex(hex),
        [CssToken::Ident(name)] => Color::from_name(name),
        [CssToken::Function(func), rest @ .., CssToken::RightParen]
            if func == "rgb" || func == "rgba" =>
        {
            parse_rgb_function(rest, func == "rgba")
        }
        _ => None,
    }
}

fn parse_rgb_function(args: &[CssToken], expect_alpha: bool) -> Option<Color> {
    let parts: Vec<&[CssToken]> = args
        .split(|t| matches!(t, CssToken::Comma))
        .map(trim_ws)
        .collect();

    let (r_tok, g_tok, b_tok, a_tok) = match parts.as_slice() {
        [r, g, b] if !expect_alpha => (r, g, b, None),
        [r, g, b, a] => (r, g, b, Some(a)),
        _ => return None,
    };

    let r = parse_channel(r_tok)?;
    let g = parse_channel(g_tok)?;
    let b = parse_channel(b_tok)?;
    let a = match a_tok {
        Some([CssToken::Number(n)]) => (n.clamp(0.0, 1.0) * 255.0).round() as u8,
        Some([CssToken::Percentage(p)]) => ((p.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u8,
        Some(_) => return None,
        None => 255,
    };

    Some(Color::rgba(r, g, b, a))
}

fn parse_channel(tokens: &[CssToken]) -> Option<u8> {
    match tokens {
        [CssToken::Number(n)] => Some(n.clamp(0.0, 255.0).round() as u8),
        [CssToken::Percentage(p)] => Some(((p.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u8),
        _ => None,
    }
}

fn parse_length(token: &CssToken) -> Option<Length> {
    match token {
        CssToken::Number(v) if *v == 0.0 => Some(Length::px(0.0)),
        CssToken::Dimension { value, unit } => match unit.as_str() {
            "px" => Some(Length::px(*value)),
            "em" => Some(Length::em(*value)),
            "rem" => Some(Length::rem(*value)),
            _ => None,
        },
        _ => None,
    }
}

fn parse_size_token(token: &CssToken, allow_auto: bool) -> Option<Size> {
    match token {
        CssToken::Ident(kw) if allow_auto && kw.eq_ignore_ascii_case("auto") => Some(Size::Auto),
        CssToken::Percentage(p) => Some(Size::Percentage(*p)),
        other => parse_length(other).map(Size::Length),
    }
}

fn parse_size(tokens: &[CssToken]) -> Option<Size> {
    let [tok] = tokens else {
        return None;
    };
    parse_size_token(tok, true)
}

fn parse_edges(tokens: &[CssToken], allow_auto: bool) -> Option<Edges<Size>> {
    let mut values = Vec::new();
    for tok in tokens {
        if matches!(tok, CssToken::Whitespace) {
            continue;
        }
        values.push(parse_size_token(tok, allow_auto)?);
    }
    Edges::from_shorthand(&values)
}

fn parse_border(tokens: &[CssToken]) -> Option<BorderValue> {
    let items: Vec<&CssToken> = tokens
        .iter()
        .filter(|t| !matches!(t, CssToken::Whitespace))
        .collect();
    if items.is_empty() || items.len() > 3 {
        return None;
    }

    let mut width: Option<Length> = None;
    let mut style: Option<BorderStyle> = None;
    let mut color: Option<Color> = None;

    for tok in items {
        if let Some(len) = parse_length(tok) {
            if width.is_some() {
                return None;
            }
            width = Some(len);
            continue;
        }
        if let CssToken::Ident(kw) = tok {
            if let Some(w) = parse_border_width_keyword(kw) {
                if width.is_some() {
                    return None;
                }
                width = Some(w);
                continue;
            }
            if let Some(st) = parse_border_style_keyword(kw) {
                if style.is_some() {
                    return None;
                }
                style = Some(st);
                continue;
            }
        }
        if let Some(c) = parse_color(std::slice::from_ref(tok)) {
            if color.is_some() {
                return None;
            }
            color = Some(c);
            continue;
        }
        return None;
    }

    let resolved_style = style.unwrap_or(BorderStyle::None);
    let resolved_width = if resolved_style == BorderStyle::None {
        Length::px(0.0)
    } else {
        width.unwrap_or(Length::px(3.0))
    };

    Some(BorderValue {
        width: resolved_width,
        style: resolved_style,
        color,
    })
}

fn parse_border_width_keyword(kw: &str) -> Option<Length> {
    match kw.to_ascii_lowercase().as_str() {
        "thin" => Some(Length::px(1.0)),
        "medium" => Some(Length::px(3.0)),
        "thick" => Some(Length::px(5.0)),
        _ => None,
    }
}

fn parse_border_style_keyword(kw: &str) -> Option<BorderStyle> {
    match kw.to_ascii_lowercase().as_str() {
        "none" => Some(BorderStyle::None),
        "solid" => Some(BorderStyle::Solid),
        "dashed" => Some(BorderStyle::Dashed),
        "dotted" => Some(BorderStyle::Dotted),
        "double" => Some(BorderStyle::Double),
        _ => None,
    }
}

fn parse_font_size(tokens: &[CssToken]) -> Option<FontSize> {
    let [tok] = tokens else {
        return None;
    };
    match tok {
        CssToken::Ident(kw) => match kw.to_ascii_lowercase().as_str() {
            "small" => Some(FontSize::Small),
            "medium" => Some(FontSize::Medium),
            "large" => Some(FontSize::Large),
            "x-large" => Some(FontSize::XLarge),
            "xx-large" => Some(FontSize::XXLarge),
            _ => None,
        },
        CssToken::Percentage(p) => Some(FontSize::Percentage(*p)),
        other => parse_length(other).map(FontSize::Length),
    }
}

fn parse_font_family(tokens: &[CssToken]) -> Option<Vec<FontFamily>> {
    let mut families = Vec::new();
    for part in tokens.split(|t| matches!(t, CssToken::Comma)) {
        let trimmed = trim_ws(part);
        if trimmed.is_empty() {
            return None;
        }
        match trimmed {
            [CssToken::String(name)] => families.push(FontFamily::Named(name.clone())),
            [CssToken::Ident(ident)] => {
                if let Some(generic) = parse_generic_font(ident) {
                    families.push(FontFamily::Generic(generic));
                } else {
                    families.push(FontFamily::Named(ident.clone()));
                }
            }
            many if many
                .iter()
                .all(|t| matches!(t, CssToken::Ident(_) | CssToken::Whitespace)) =>
            {
                let joined = many
                    .iter()
                    .filter_map(|t| match t {
                        CssToken::Ident(s) => Some(s.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                if joined.is_empty() {
                    return None;
                }
                families.push(FontFamily::Named(joined));
            }
            _ => return None,
        }
    }

    if families.is_empty() {
        None
    } else {
        Some(families)
    }
}

fn parse_generic_font(ident: &str) -> Option<GenericFont> {
    match ident.to_ascii_lowercase().as_str() {
        "serif" => Some(GenericFont::Serif),
        "sans-serif" => Some(GenericFont::SansSerif),
        "monospace" => Some(GenericFont::Monospace),
        "cursive" => Some(GenericFont::Cursive),
        "fantasy" => Some(GenericFont::Fantasy),
        _ => None,
    }
}

fn parse_font_weight(tokens: &[CssToken]) -> Option<FontWeight> {
    let [tok] = tokens else {
        return None;
    };
    match tok {
        CssToken::Ident(kw) => match kw.to_ascii_lowercase().as_str() {
            "normal" => Some(FontWeight::NORMAL),
            "bold" => Some(FontWeight::BOLD),
            _ => None,
        },
        CssToken::Number(n) if *n >= 1.0 && *n <= 1000.0 => Some(FontWeight(n.round() as u16)),
        _ => None,
    }
}

fn parse_text_align(tokens: &[CssToken]) -> Option<TextAlign> {
    let [CssToken::Ident(kw)] = tokens else {
        return None;
    };
    match kw.to_ascii_lowercase().as_str() {
        "left" => Some(TextAlign::Left),
        "right" => Some(TextAlign::Right),
        "center" => Some(TextAlign::Center),
        "justify" => Some(TextAlign::Justify),
        "start" => Some(TextAlign::Start),
        "end" => Some(TextAlign::End),
        _ => None,
    }
}

fn trim_ws(tokens: &[CssToken]) -> &[CssToken] {
    let start = tokens
        .iter()
        .position(|t| !matches!(t, CssToken::Whitespace))
        .unwrap_or(tokens.len());
    let end = tokens
        .iter()
        .rposition(|t| !matches!(t, CssToken::Whitespace))
        .map_or(start, |idx| idx + 1);
    &tokens[start..end]
}
