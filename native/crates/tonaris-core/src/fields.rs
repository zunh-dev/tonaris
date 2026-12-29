//! Value entry for album fields (FR-03.10).
use crate::{normalize::space, tables::MAX_TEXT_VALUE_LENGTH, wire::FieldType};

/// # Errors
/// Returns the field or option conflict after applying X-06.
pub fn unique<'a>(
    raw: &str,
    names: impl Iterator<Item = &'a str>,
    option: bool,
) -> Result<String, String> {
    use crate::{normalize::name_key, tables::MAX_NAME_LENGTH};
    let text = raw.trim_matches(space);
    if text.is_empty() {
        return Err(if option {
            "Give each option a label."
        } else {
            "Give the field a name."
        }
        .to_owned());
    }
    if text.chars().count() > MAX_NAME_LENGTH {
        return Err(format!(
            "{} can be at most {MAX_NAME_LENGTH} characters.",
            if option { "Labels" } else { "Names" }
        ));
    }
    let key = name_key(text);
    for other in names {
        if name_key(other) == key {
            return Err(format!(
                "'{other}' already exists. Choose another {}.",
                if option { "label" } else { "name" }
            ));
        }
    }
    Ok(text.to_owned())
}

/// Clear only the selected option, keeping the field applied.
pub fn deselect(value: &mut serde_json::Value, option: &str) -> bool {
    if let Some(items) = value.as_array_mut() {
        let n = items.len();
        items.retain(|i| i != option);
        if n == items.len() {
            return false;
        }
        if !items.is_empty() {
            return true;
        }
    } else if value.as_str() != Some(option) {
        return false;
    }
    *value = serde_json::Value::Null;
    true
}

fn decimal(text: &str) -> bool {
    let number = text.strip_prefix('-').unwrap_or(text);
    let digits = |part: &str| part.bytes().all(|c| c.is_ascii_digit());
    number.split_once('.').map_or_else(
        || !number.is_empty() && digits(number),
        |(a, b)| digits(a) && !b.is_empty() && digits(b),
    )
}
fn date(text: &str) -> bool {
    text.len() == 10 && crate::import::year(text).is_some()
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
