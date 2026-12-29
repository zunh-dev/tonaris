//! Value entry for album fields (FR-03.10).
use crate::{normalize::space, tables::MAX_TEXT_VALUE_LENGTH, wire::FieldType};

fn decimal(text: &str) -> bool {
    let number = text.strip_prefix('-').unwrap_or(text);
    let digits = |part: &str| part.bytes().all(|c| c.is_ascii_digit());
    number.split_once('.').map_or_else(
        || !number.is_empty() && digits(number),
        |(a, b)| digits(a) && !b.is_empty() && digits(b),
    )
}
fn date(text: &str) -> bool {
    let mut parts = text.split('-');
    let mut read = |length: usize| {
        parts
            .next()
            .filter(|s| s.len() == length && s.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|s| s.parse::<u32>().ok())
    };
    let (Some(year), Some(month), Some(day)) = (read(4), read(2), read(2)) else {
        return false;
    };
    let days = match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 400 == 0 || year % 4 == 0 && year % 100 != 0 => 29,
        2 => 28,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    };
    year >= 100 && parts.next().is_none() && (1..=days).contains(&day)
}
/// # Errors
/// Returns the field's refusal for an invalid value.
pub fn entered(kind: &FieldType, raw: &str) -> Result<Option<String>, &'static str> {
    let value = raw.trim_matches(space);
    if value.is_empty() {
        return Ok(None);
    }
    match kind {
        FieldType::Text if value.chars().count() > MAX_TEXT_VALUE_LENGTH => {
            Err("Shorten the text to 2,000 characters.")
        }
        FieldType::Number if !decimal(value) => Err("Enter a number, such as 4.5."),
        FieldType::Date if !date(value) => Err("Enter a date as YYYY-MM-DD, such as 2026-10-28."),
        FieldType::Date | FieldType::Number | FieldType::Text => Ok(Some(value.to_owned())),
        _ => Err("Choose a value."),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_values() {
        assert_eq!(
            entered(&FieldType::Number, " -.5 "),
            Ok(Some("-.5".to_owned()))
        );
        for invalid in ["+4", "12.", "-", "1e5", "--1.0"] {
            assert!(entered(&FieldType::Number, invalid).is_err());
        }
        assert!(entered(&FieldType::Date, "2000-02-29").is_ok());
        assert!(entered(&FieldType::Date, "1900-02-29").is_err());
        assert!(entered(&FieldType::Date, "2026-04-31").is_err());
        assert_eq!(entered(&FieldType::Text, " "), Ok(None));
    }
}
