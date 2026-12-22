/// Keystroke-level filtering for the answer field. This is a UX convenience
/// only: the engine remains the authoritative parser at submission time.
pub fn sanitize_numeric_input(raw: &str, allow_decimal: bool) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut saw_dot = false;

    for (index, ch) in raw.chars().enumerate() {
        match ch {
            '0'..='9' => cleaned.push(ch),
            '-' if index == 0 => cleaned.push(ch),
            '.' if allow_decimal && !saw_dot => {
                saw_dot = true;
                cleaned.push(ch);
            }
            _ => {}
        }
    }

    cleaned
}

pub fn has_digit(raw: &str) -> bool {
    raw.chars().any(|ch| ch.is_ascii_digit())
}
