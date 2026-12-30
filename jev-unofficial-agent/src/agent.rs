//! The agent: the `arguments` of its template.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

// Every member is stated here and nowhere else: `--schema` prints this
// type's JSON Schema, which is the `schema` of the image's
// `.diverge/DIVERGE.md`, and `/register` reads the arguments as this
// type. An unknown member is refused, so a misspelled setting is never
// silently ignored.

/// A Jev agent: which of TypeSafe's Jev models answers its structured
/// decisions, the keyring it signs in from, and which of Jev's
/// experimental features it opts in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    /// The model, as TypeSafe names it: an alias, `jev-latest` or
    /// `jev-preview`, or a version, as `jev-1.14.0`. An alias moves
    /// when TypeSafe moves it; a version does not.
    pub model: String,
    /// The keyring the agent signs in from, by its tool template's
    /// id.
    #[schemars(length(equal = 64), pattern(r"^[0-9a-f]{64}$"))]
    pub keyring: String,
    /// The most seconds one decision may spend waiting, in all, where
    /// Jev says to wait. A wait that would go past it fails the
    /// decision at once; `0` never waits.
    pub max_wait_seconds: u64,
    /// Whether to ask Jev for its long context: 262k tokens for a
    /// request and for each question, where it otherwise takes 64k
    /// for a request and 32k for each question. TypeSafe calls it
    /// experimental, and slower and less accurate. Absent, `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub long_context: bool,
    /// Whether a decision may carry images: PNG and JPEG, in its
    /// prompt, its questions' instructions, and its choices. TypeSafe
    /// calls images experimental. `false` refuses a decision that
    /// carries one. Absent, `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub images: bool,
}

impl Agent {
    /// Why the arguments, read, are not an agent's: a model of no
    /// name, or a keyring that is no template's id.
    pub fn checked(self) -> Result<Agent, String> {
        if self.model.trim().is_empty() {
            return Err("`model` names a Jev model, and is not empty".to_owned());
        }
        let id = &self.keyring;
        if id.len() != 64 || !id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
            return Err(format!("`keyring` is a tool template's id, 64 lowercase hexadecimal characters, and {id:?} is not"));
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_read() {
        let keyring = "a1".repeat(32);
        let least = format!(r#"{{"model":"jev-latest","keyring":"{keyring}","max_wait_seconds":600}}"#);
        let agent: Agent = serde_json::from_str(&least).expect("an agent");
        assert_eq!(agent, Agent { model: "jev-latest".to_owned(), keyring: keyring.clone(), max_wait_seconds: 600, long_context: false, images: false });
        // What is not opted in to is not written back.
        assert_eq!(serde_json::to_string(&agent).expect("JSON"), least);
        let opted: Agent = serde_json::from_str(&format!(r#"{{"model":"jev-1.14.0","keyring":"{keyring}","max_wait_seconds":600,"long_context":true,"images":true}}"#)).expect("an agent");
        assert!(opted.long_context && opted.images);
        // All three are required, and nothing else is taken.
        for without in [r#"{"model":"jev-latest","max_wait_seconds":600}"#.to_owned(), format!(r#"{{"keyring":"{keyring}","max_wait_seconds":600}}"#), format!(r#"{{"model":"jev-latest","keyring":"{keyring}"}}"#)] {
            assert!(serde_json::from_str::<Agent>(&without).is_err(), "{without}");
        }
        assert!(serde_json::from_str::<Agent>(&format!(r#"{{"model":"jev-latest","keyring":"{keyring}","max_wait_seconds":600,"keyring_manager":true}}"#)).is_err());
        // A model of no name is no model.
        assert!(Agent { model: " ".to_owned(), ..agent.clone() }.checked().is_err());
        assert!(agent.checked().is_ok());
    }

    #[test]
    fn the_keyring_is_named_by_its_template_id() {
        let of = |keyring: &str| Agent { model: "jev-latest".to_owned(), keyring: keyring.to_owned(), max_wait_seconds: 600, long_context: false, images: false }.checked();
        assert!(of(&"a1".repeat(32)).is_ok());
        for id in ["", "my-keyring", &"a".repeat(63), &"a".repeat(65), &"A1".repeat(32), &"g".repeat(64), &format!("sha256:{}", "a".repeat(57))] {
            assert!(of(id).is_err(), "{id}");
        }
    }
}
