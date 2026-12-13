//! HTML character reference (entity) decoding following WHATWG HTML §13.2.5.72–75.

/// Decodes a character reference starting immediately after `'&'`.
///
/// Returns `Some((decoded, bytes_consumed))` if a valid character reference was
/// matched, or `None` if `'&'` should be treated as a literal character.
pub fn decode_character_reference(after_amp: &str, in_attribute: bool) -> Option<(String, usize)> {
    if after_amp.is_empty() {
        return None;
    }

    if let Some(after_hash) = after_amp.strip_prefix('#') {
        return decode_numeric_reference(after_hash);
    }

    decode_named_reference(after_amp, in_attribute)
}

fn decode_numeric_reference(after_hash: &str) -> Option<(String, usize)> {
    let (is_hex, digits_slice, prefix_len) = if let Some(rest) = after_hash.strip_prefix(['x', 'X'])
    {
        (true, rest, 2)
    } else {
        (false, after_hash, 1)
    };

    let digit_end = digits_slice
        .bytes()
        .position(|b| {
            if is_hex {
                !b.is_ascii_hexdigit()
            } else {
                !b.is_ascii_digit()
            }
        })
        .unwrap_or(digits_slice.len());

    if digit_end == 0 {
        return None;
    }

    let raw_digits = &digits_slice[..digit_end];
    let has_semicolon = digits_slice[digit_end..].starts_with(';');
    let consumed = prefix_len + digit_end + usize::from(has_semicolon);

    let radix = if is_hex { 16 } else { 10 };
    let code_point = u32::from_str_radix(raw_digits, radix).unwrap_or(0x11_0000);
    let ch = map_numeric_code_point(code_point);

    Some((ch.to_string(), consumed))
}

/// Maps a numeric character reference code point according to WHATWG HTML §13.2.5.75.
const fn map_numeric_code_point(cp: u32) -> char {
    match cp {
        0x00 | 0xD800..=0xDFFF | 0x11_0000..=u32::MAX => '\u{FFFD}',
        0x80 => '\u{20AC}', // EURO SIGN
        0x82 => '\u{201A}', // SINGLE LOW-9 QUOTATION MARK
        0x83 => '\u{0192}', // LATIN SMALL LETTER F WITH HOOK
        0x84 => '\u{201E}', // DOUBLE LOW-9 QUOTATION MARK
        0x85 => '\u{2026}', // HORIZONTAL ELLIPSIS
        0x86 => '\u{2020}', // DAGGER
        0x87 => '\u{2021}', // DOUBLE DAGGER
        0x88 => '\u{02C6}', // MODIFIER LETTER CIRCUMFLEX ACCENT
        0x89 => '\u{2030}', // PER MILLE SIGN
        0x8A => '\u{0160}', // LATIN CAPITAL LETTER S WITH CARON
        0x8B => '\u{2039}', // SINGLE LEFT-POINTING ANGLE QUOTATION MARK
        0x8C => '\u{0152}', // LATIN CAPITAL LIGATURE OE
        0x8E => '\u{017D}', // LATIN CAPITAL LETTER Z WITH CARON
        0x91 => '\u{2018}', // LEFT SINGLE QUOTATION MARK
        0x92 => '\u{2019}', // RIGHT SINGLE QUOTATION MARK
        0x93 => '\u{201C}', // LEFT DOUBLE QUOTATION MARK
        0x94 => '\u{201D}', // RIGHT DOUBLE QUOTATION MARK
        0x95 => '\u{2022}', // BULLET
        0x96 => '\u{2013}', // EN DASH
        0x97 => '\u{2014}', // EM DASH
        0x98 => '\u{02DC}', // SMALL TILDE
        0x99 => '\u{2122}', // TRADE MARK SIGN
        0x9A => '\u{0161}', // LATIN SMALL LETTER S WITH CARON
        0x9B => '\u{203A}', // SINGLE RIGHT-POINTING ANGLE QUOTATION MARK
        0x9C => '\u{0153}', // LATIN SMALL LIGATURE OE
        0x9E => '\u{017E}', // LATIN SMALL LETTER Z WITH CARON
        0x9F => '\u{0178}', // LATIN CAPITAL LETTER Y WITH DIAERESIS
        _ => match char::from_u32(cp) {
            Some(c) => c,
            None => '\u{FFFD}',
        },
    }
}

fn decode_named_reference(after_amp: &str, in_attribute: bool) -> Option<(String, usize)> {
    let name_end = after_amp
        .bytes()
        .position(|b| !b.is_ascii_alphanumeric())
        .unwrap_or(after_amp.len());

    if name_end == 0 {
        return None;
    }

    let has_semicolon = after_amp[name_end..].starts_with(';');
    if has_semicolon {
        let name = &after_amp[..name_end];
        if let Some(decoded) = lookup_named_entity(name) {
            return Some((decoded.to_owned(), name_end + 1));
        }
        return None;
    }

    // Legacy entities without trailing semicolon.
    // Per WHATWG §13.2.5.73, in attribute values if the next character is '=' or
    // ASCII alphanumeric, do not consume the reference.
    if in_attribute {
        if let Some(next_byte) = after_amp.as_bytes().get(name_end) {
            if *next_byte == b'=' || next_byte.is_ascii_alphanumeric() {
                return None;
            }
        }
    }

    // Try longest legacy prefix match (e.g. `amp`, `lt`, `gt`, `quot`, `nbsp`).
    for len in (1..=name_end).rev() {
        let candidate = &after_amp[..len];
        if let Some(decoded) = lookup_legacy_entity(candidate) {
            if in_attribute {
                if let Some(next_byte) = after_amp.as_bytes().get(len) {
                    if *next_byte == b'=' || next_byte.is_ascii_alphanumeric() {
                        return None;
                    }
                }
            }
            return Some((decoded.to_owned(), len));
        }
    }

    None
}

fn lookup_legacy_entity(name: &str) -> Option<&'static str> {
    match name {
        "amp" | "AMP" => Some("&"),
        "lt" | "LT" => Some("<"),
        "gt" | "GT" => Some(">"),
        "quot" | "QUOT" => Some("\""),
        "nbsp" => Some("\u{00A0}"),
        "copy" => Some("\u{00A9}"),
        "reg" => Some("\u{00AE}"),
        _ => None,
    }
}

fn lookup_named_entity(name: &str) -> Option<&'static str> {
    match name {
        "amp" | "AMP" => Some("&"),
        "lt" | "LT" => Some("<"),
        "gt" | "GT" => Some(">"),
        "quot" | "QUOT" => Some("\""),
        "apos" => Some("'"),
        "nbsp" => Some("\u{00A0}"),
        "ensp" => Some("\u{2002}"),
        "emsp" => Some("\u{2003}"),
        "thinsp" => Some("\u{2009}"),
        "zwnj" => Some("\u{200C}"),
        "zwj" => Some("\u{200D}"),
        "copy" | "COPY" => Some("\u{00A9}"),
        "reg" | "REG" => Some("\u{00AE}"),
        "trade" | "TRADE" => Some("\u{2122}"),
        "ndash" => Some("\u{2013}"),
        "mdash" => Some("\u{2014}"),
        "hellip" => Some("\u{2026}"),
        "lsquo" => Some("\u{2018}"),
        "rsquo" => Some("\u{2019}"),
        "ldquo" => Some("\u{201C}"),
        "rdquo" => Some("\u{201D}"),
        "laquo" => Some("\u{00AB}"),
        "raquo" => Some("\u{00BB}"),
        "bull" => Some("\u{2022}"),
        "middot" => Some("\u{00B7}"),
        "times" => Some("\u{00D7}"),
        "divide" => Some("\u{00F7}"),
        "plusmn" => Some("\u{00B1}"),
        "deg" => Some("\u{00B0}"),
        "euro" => Some("\u{20AC}"),
        "pound" => Some("\u{00A3}"),
        "yen" => Some("\u{00A5}"),
        "cent" => Some("\u{00A2}"),
        "sect" => Some("\u{00A7}"),
        "para" => Some("\u{00B6}"),
        "alpha" => Some("\u{03B1}"),
        "beta" => Some("\u{03B2}"),
        "gamma" => Some("\u{03B3}"),
        "delta" => Some("\u{03B4}"),
        "pi" => Some("\u{03C0}"),
        "omega" => Some("\u{03C9}"),
        "larr" => Some("\u{2190}"),
        "uarr" => Some("\u{2191}"),
        "rarr" => Some("\u{2192}"),
        "darr" => Some("\u{2193}"),
        "harr" => Some("\u{2194}"),
        "check" => Some("\u{2713}"),
        "cross" => Some("\u{2717}"),
        _ => None,
    }
}
