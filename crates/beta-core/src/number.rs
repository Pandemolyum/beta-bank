//! Reading a decimal number at the start of a text.

/// Splits `text` into the number it starts with and the rest.
///
/// A number is `["-"] digits ["." digits]`. This is stricter than
/// `f64::from_str`, which also accepts `inf`, `NaN`, `1e3`, `.5` and `+5`.
pub(crate) fn split_number(text: &str) -> Option<(&str, &str)> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let after_whole = skip_digits(unsigned)?;
    let rest = after_whole
        .strip_prefix('.')
        .and_then(skip_digits)
        .unwrap_or(after_whole);
    Some((text.strip_suffix(rest)?, rest))
}

/// The text after its leading digits, or `None` if it starts with no digit.
fn skip_digits(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    (rest.len() < text.len()).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_after_the_longest_number() {
        assert_eq!(split_number("0.40B:"), Some(("0.40", "B:")));
        assert_eq!(split_number("-1"), Some(("-1", "")));
        assert_eq!(split_number("1.2.3"), Some(("1.2", ".3")));
        assert_eq!(split_number("5.m"), Some(("5", ".m")));
    }

    #[test]
    fn rejects_text_that_starts_with_no_number() {
        for text in ["", "-", ".5", "+5", "inf", "NaN", "é1", "٣"] {
            assert_eq!(split_number(text), None, "{text:?}");
        }
    }
}
