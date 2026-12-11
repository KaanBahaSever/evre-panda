//! Lenient reading of what tools written for Discord send (ADR-138, as
//! amended by ADR-169): webhook bodies and embeds made by scripts (FiveM
//! logs, CI bots) that were only ever tried against Discord, which forgives
//! a lot. A field that is `null`, an empty string where nothing is meant, a
//! number where text is meant, or a colour written as text reads as what
//! the tool meant instead of failing the whole message. What we send out
//! keeps one form.

use serde::Deserialize;
use serde::de::{self, Deserializer};

/// Text, a number or a boolean.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stringish {
    Text(String),
    Bool(bool),
    Unsigned(u64),
    Signed(i64),
    Float(f64),
}

impl Stringish {
    fn into_text(self) -> String {
        match self {
            Self::Text(text) => text,
            Self::Bool(value) => value.to_string(),
            Self::Unsigned(value) => value.to_string(),
            Self::Signed(value) => value.to_string(),
            Self::Float(value) => value.to_string(),
        }
    }
}

/// Text that may come as a number or a boolean (`"value": 21`); `null` is
/// empty.
pub(crate) fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<Stringish>::deserialize(deserializer)?
        .map(Stringish::into_text)
        .unwrap_or_default())
}

/// Optional text: `null` and a blank string are nothing.
pub(crate) fn opt_text<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Ok(Option::<Stringish>::deserialize(deserializer)?
        .map(Stringish::into_text)
        .filter(|text| !text.trim().is_empty()))
}

/// `null` as the type's default (`"embeds": null`, `"inline": null`).
pub(crate) fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// A colour: a number, or text holding one in decimal (`"16711680"`) or
/// hexadecimal (`"#ff0000"`, `"0xff0000"`); `null` and a blank string are
/// none. A value that is no colour at all is an error.
pub(crate) fn color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    let Some(raw) = Option::<Stringish>::deserialize(deserializer)? else {
        return Ok(None);
    };
    let wrong = || de::Error::custom("color: a number, or \"#rrggbb\"");
    match raw {
        Stringish::Unsigned(value) => u32::try_from(value).map(Some).map_err(|_| wrong()),
        // 16711680.0 from a script that only has floats.
        Stringish::Float(value)
            if value.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&value) =>
        {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked to be a whole number in range"
            )]
            Ok(Some(value as u32))
        }
        Stringish::Text(text) => {
            let text = text.trim();
            if text.is_empty() {
                return Ok(None);
            }
            let hex = text
                .strip_prefix('#')
                .or_else(|| text.strip_prefix("0x"))
                .or_else(|| text.strip_prefix("0X"));
            match hex {
                Some(digits) => u32::from_str_radix(digits, 16),
                None => text.parse(),
            }
            .map(Some)
            .map_err(|_| wrong())
        }
        _ => Err(wrong()),
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    struct Probe {
        #[serde(default, deserialize_with = "super::text")]
        text: String,
        #[serde(default, deserialize_with = "super::opt_text")]
        opt: Option<String>,
        #[serde(default, deserialize_with = "super::null_default")]
        list: Vec<u8>,
        #[serde(default, deserialize_with = "super::color")]
        color: Option<u32>,
    }

    fn probe(json: &str) -> Probe {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn text_takes_numbers_booleans_and_null() {
        assert_eq!(probe(r#"{"text": "a"}"#).text, "a");
        assert_eq!(probe(r#"{"text": 21}"#).text, "21");
        assert_eq!(probe(r#"{"text": -3}"#).text, "-3");
        assert_eq!(probe(r#"{"text": 1.5}"#).text, "1.5");
        assert_eq!(probe(r#"{"text": true}"#).text, "true");
        assert_eq!(probe(r#"{"text": null}"#).text, "");
        assert_eq!(probe("{}").text, "");
    }

    #[test]
    fn blank_optional_text_is_nothing() {
        assert_eq!(probe(r#"{"opt": "x"}"#).opt.as_deref(), Some("x"));
        assert_eq!(probe(r#"{"opt": 7}"#).opt.as_deref(), Some("7"));
        assert_eq!(probe(r#"{"opt": ""}"#).opt, None);
        assert_eq!(probe(r#"{"opt": "  "}"#).opt, None);
        assert_eq!(probe(r#"{"opt": null}"#).opt, None);
    }

    #[test]
    fn null_is_the_default() {
        assert!(probe(r#"{"list": null}"#).list.is_empty());
        assert_eq!(probe(r#"{"list": [1]}"#).list, [1]);
    }

    #[test]
    fn colours_as_numbers_and_as_text() {
        assert_eq!(probe(r#"{"color": 16711680}"#).color, Some(0x00FF_0000));
        assert_eq!(probe(r#"{"color": 16711680.0}"#).color, Some(0x00FF_0000));
        assert_eq!(probe(r#"{"color": "16711680"}"#).color, Some(0x00FF_0000));
        assert_eq!(probe(r##"{"color": "#ff0000"}"##).color, Some(0x00FF_0000));
        assert_eq!(probe(r#"{"color": "0xFF0000"}"#).color, Some(0x00FF_0000));
        assert_eq!(probe(r#"{"color": null}"#).color, None);
        assert_eq!(probe(r#"{"color": ""}"#).color, None);
        for wrong in [
            r#"{"color": "red"}"#,
            r#"{"color": -1}"#,
            r#"{"color": 1.5}"#,
            r#"{"color": true}"#,
        ] {
            assert!(serde_json::from_str::<Probe>(wrong).is_err(), "{wrong}");
        }
    }
}
