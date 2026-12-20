// Derived from maud-0.28.0/src/escape.rs.

// KEEP IN SYNC with `macros/src/escape.rs` (the compile-time copy): same code, same tests.

use alloc::string::String;

/// Appends `input` to `output`, escaping `&`, `<`, `>` and `"` for HTML.
pub(crate) fn escape_to_string(input: &str, output: &mut String) {
    let mut start = 0;
    for (index, byte) in input.bytes().enumerate() {
        let replacement = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            _ => continue,
        };
        // The escaped bytes are ASCII, so `index` and `index + 1` are char boundaries.
        output.push_str(&input[start..index]);
        output.push_str(replacement);
        start = index + 1;
    }
    output.push_str(&input[start..]);
}

#[cfg(test)]
mod test {
    use alloc::string::String;

    use super::escape_to_string;

    fn escape(input: &str) -> String {
        let mut output = String::new();
        escape_to_string(input, &mut output);
        output
    }

    #[test]
    fn it_works() {
        assert_eq!(
            escape("<script>launchMissiles()</script>"),
            "&lt;script&gt;launchMissiles()&lt;/script&gt;"
        );
    }

    #[test]
    fn all_escaped_characters() {
        assert_eq!(escape(r#"&<>""#), "&amp;&lt;&gt;&quot;");
        assert_eq!(escape("'"), "'");
    }

    #[test]
    fn empty_and_plain() {
        assert_eq!(escape(""), "");
        assert_eq!(escape("plain text"), "plain text");
    }

    #[test]
    fn appends_to_existing_output() {
        let mut output = String::from("a");
        escape_to_string("<b>", &mut output);
        assert_eq!(output, "a&lt;b&gt;");
    }

    #[test]
    fn multi_byte_utf8_next_to_escaped_characters() {
        assert_eq!(escape("é<ñ>ç"), "é&lt;ñ&gt;ç");
        assert_eq!(escape("&日本\"語&"), "&amp;日本&quot;語&amp;");
        assert_eq!(escape("«naïve café»"), "«naïve café»");
    }
}
