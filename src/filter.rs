use strip_ansi_escapes::strip;

/// Remove ANSI escape codes from a byte slice, returning a String.
/// Non-UTF8 bytes are replaced with the Unicode replacement character.
pub fn strip_ansi(input: &[u8]) -> String {
    let stripped = strip(input);
    String::from_utf8_lossy(&stripped).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_plain_text() {
        assert_eq!(strip_ansi(b"hello world"), "hello world");
    }

    #[test]
    fn test_strip_color_codes() {
        assert_eq!(
            strip_ansi(b"\x1b[31merror\x1b[0m: something went wrong"),
            "error: something went wrong"
        );
    }

    #[test]
    fn test_strip_empty() {
        assert_eq!(strip_ansi(b""), "");
    }

    #[test]
    fn test_strip_bold_and_underline() {
        assert_eq!(
            strip_ansi(b"\x1b[1m\x1b[4mwarning\x1b[0m: unused variable"),
            "warning: unused variable"
        );
    }
}
