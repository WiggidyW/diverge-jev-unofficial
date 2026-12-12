//! The agent: the `arguments` of its template.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

// Every member is stated here and nowhere else: `--schema` prints this
// type's JSON Schema, which is the `schema` of the image's
// `.diverge/DIVERGE.md`, and `/register` reads the arguments as this
// type. An unknown member is refused, so a misspelled setting is never
// silently ignored.

/// A Jev agent: which of TypeSafe's Jev models answers its structured
/// decisions, whether it may manage its keyring, and which of Jev's
/// experimental features it opts in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    /// The model, as TypeSafe names it: an alias, `jev-latest` or
    /// `jev-preview`, or a version, as `jev-1.14.0`. An alias moves
    /// when TypeSafe moves it; a version does not.
    pub model: String,
    /// Whether the agent may manage the credential in its keyring: set
    /// the API key, and list the runs made on it. The agent has the
    /// keyring either way. `false` leaves it no tool of the keyring's
    /// to call. Required: neither is the default.
    pub keyring_manager: bool,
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
    /// name.
    pub fn checked(self) -> Result<Agent, String> {
        if self.model.trim().is_empty() {
            return Err("`model` names a Jev model, and is not empty".to_owned());
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_read() {
        let agent: Agent = serde_json::from_str(r#"{"model":"jev-latest","keyring_manager":false}"#).expect("an agent");
        assert_eq!(agent, Agent { model: "jev-latest".to_owned(), keyring_manager: false, long_context: false, images: false });
        // What is not opted in to is not written back.
        assert_eq!(serde_json::to_string(&agent).expect("JSON"), r#"{"model":"jev-latest","keyring_manager":false}"#);
        let opted: Agent = serde_json::from_str(r#"{"model":"jev-1.14.0","keyring_manager":true,"long_context":true,"images":true}"#).expect("an agent");
        assert!(opted.keyring_manager && opted.long_context && opted.images);
        // Both are required, and nothing else is taken.
        assert!(serde_json::from_str::<Agent>(r#"{"model":"jev-latest"}"#).is_err());
        assert!(serde_json::from_str::<Agent>(r#"{"keyring_manager":true}"#).is_err());
        assert!(serde_json::from_str::<Agent>(r#"{"model":"jev-latest","keyring_manager":true,"temperature":1}"#).is_err());
        // A model of no name is no model.
        assert!(serde_json::from_str::<Agent>(r#"{"model":" ","keyring_manager":true}"#).expect("read").checked().is_err());
        assert!(agent.checked().is_ok());
    }
}
