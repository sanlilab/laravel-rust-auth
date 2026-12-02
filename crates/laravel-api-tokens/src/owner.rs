use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The text form of a user's key, as the `tokenable_id` column stores it.
///
/// Integer, UUID, ULID, and string keys all round-trip through the same text column.
pub(crate) fn key_to_text<Id: Serialize>(id: &Id) -> laravel::Result<String> {
    Ok(match serde_json::to_value(id)? {
        Value::String(text) => text,
        other => other.to_string(),
    })
}

pub(crate) fn key_from_text<Id: DeserializeOwned>(text: &str) -> Option<Id> {
    serde_json::from_str(text)
        .ok()
        .or_else(|| serde_json::from_value(Value::String(text.to_owned())).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_keys_round_trip() {
        let text = key_to_text(&42_i64).unwrap();

        assert_eq!(text, "42");
        assert_eq!(key_from_text::<i64>(&text), Some(42));
    }

    #[test]
    fn string_keys_round_trip_even_when_they_look_like_numbers() {
        let text = key_to_text(&"007".to_owned()).unwrap();

        assert_eq!(key_from_text::<String>(&text).as_deref(), Some("007"));
    }

    #[test]
    fn a_string_key_never_parses_as_an_integer_key() {
        assert_eq!(key_from_text::<i64>("abc"), None);
    }
}
