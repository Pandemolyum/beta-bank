//! Reads the visible text of HTML.
//!
//! Not a complete HTML parser. The authors on Wikimedia Commons are short, and in a sample
//! of 400 photos they had only links and `&amp;`. The app shows the result as text and never
//! as HTML, so a form that is read wrongly can look odd, but can't run code.

/// The visible text of a short piece of HTML, such as an author on Commons.
///
/// Tags are left out, and `<br>` becomes a space. An unknown entity stays as it is. Repeated
/// spaces become one.
pub fn plain_text(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(first) = rest.chars().next() {
        let after = rest.get(first.len_utf8()..).unwrap_or_default();
        rest = match first {
            '<' if after.starts_with(starts_tag) => {
                // Without an end, the rest is a part of the tag.
                let Some((tag, after)) = after.split_once('>') else {
                    break;
                };
                if is_line_break(tag) {
                    text.push(' ');
                }
                after
            }
            '&' => match entity(after) {
                Some((character, after)) => {
                    text.push(character);
                    after
                }
                None => {
                    text.push('&');
                    after
                }
            },
            _ => {
                text.push(first);
                after
            }
        };
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

/// `a < b` has no tag.
fn starts_tag(character: char) -> bool {
    character.is_ascii_alphabetic() || matches!(character, '/' | '!')
}

fn is_line_break(tag: &str) -> bool {
    let name = tag.split([' ', '/']).next().unwrap_or_default();
    name.eq_ignore_ascii_case("br")
}

/// The character of the entity at the start of `text`, which begins after the `&`, and the
/// rest.
fn entity(text: &str) -> Option<(char, &str)> {
    let (name, rest) = text.split_once(';')?;
    let character = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => numbered(name.strip_prefix('#')?)?,
    };
    Some((character, rest))
}

/// `39`, or `x27` for a hexadecimal number.
fn numbered(text: &str) -> Option<char> {
    let (digits, radix) = match text.strip_prefix(['x', 'X']) {
        Some(digits) => (digits, 16),
        None => (text, 10),
    };
    // `from_str_radix` also accepts a sign.
    if !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let character = char::from_u32(u32::from_str_radix(digits, radix).ok()?)?;
    (!character.is_control() || character.is_whitespace()).then_some(character)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authors_become_plain_text() {
        // Real authors.
        for (html, text) in [
            (
                r#"<a href="//commons.wikimedia.org/wiki/User:Jvaclavik" title="User:Jvaclavik">Jvaclavik</a>"#,
                "Jvaclavik",
            ),
            (
                r#"OpenStreetMap user <a class="external text" href="https://commons.wikimedia.org/wiki/User:Blowfish84">Blowfish84</a>"#,
                "OpenStreetMap user Blowfish84",
            ),
            ("Boolder Team", "Boolder Team"),
            (
                r#"<a href="//commons.wikimedia.org/w/index.php?title=User:Adamfranco&amp;action=edit&amp;redlink=1" class="new">Adamfranco</a>"#,
                "Adamfranco",
            ),
        ] {
            assert_eq!(plain_text(html), text);
        }
    }

    #[test]
    fn entities_are_decoded() {
        for (html, text) in [
            ("A &amp; B", "A & B"),
            ("&lt;i&gt; &quot;x&quot; &apos;", "<i> \"x\" '"),
            ("&#39;&#x27;&#X27;", "'''"),
            ("a&nbsp;b&#160;c", "a b c"),
            // Decoded once.
            ("&amp;lt;", "&lt;"),
            // Not an entity that we know, or not a character.
            ("&unknown;", "&unknown;"),
            ("&#0;&#27;&#xD800;&#x110000;", "&#0;&#27;&#xD800;&#x110000;"),
            ("&#99999999999;&#;&#x;&#+39;", "&#99999999999;&#;&#x;&#+39;"),
            ("Me & you; us", "Me & you; us"),
            ("AT&T", "AT&T"),
        ] {
            assert_eq!(plain_text(html), text, "{html}");
        }
    }

    #[test]
    fn tags_are_left_out() {
        for (html, text) in [
            ("a<br>b<BR/>c<br />d", "a b c d"),
            ("a<b>b</b><!-- c -->d", "abd"),
            ("a < b", "a < b"),
            ("1 <3 2 <", "1 <3 2 <"),
            ("x <a href=", "x"),
            ("", ""),
            ("<i></i>", ""),
            (" a \n\t b ", "a b"),
            ("é<i>š</i>🙂", "éš🙂"),
        ] {
            assert_eq!(plain_text(html), text, "{html}");
        }
    }
}
