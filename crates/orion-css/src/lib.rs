//! CSS declaration parser prototype; not a CSS Syntax implementation.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub property: String,
    pub value: String,
}

/// Parses simple semicolon-separated property/value pairs.
/// CSS tokenization, comments, escapes, strings and nested functions are TODO.
#[must_use]
pub fn parse_declarations(input: &str) -> Vec<Declaration> {
    input
        .split(';')
        .filter_map(|part| {
            let (property, value) = part.split_once(':')?;
            let property = property.trim();
            let value = value.trim();

            if property.is_empty() || value.is_empty() {
                return None;
            }

            Some(Declaration {
                property: property.to_owned().to_ascii_lowercase(),
                value: value.to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_declarations() {
        let result = parse_declarations("color: red; font-size: 16px");
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].property, "color");
        assert_eq!(result[1].value, "16px");
    }
}
