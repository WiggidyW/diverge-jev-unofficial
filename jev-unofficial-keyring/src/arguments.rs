//! What the tool takes as its arguments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which Jev agents the keyring is for.
//
// The tool holds the credential the Jev agent signs in with: one
// TypeSafe API key. It is one for every agent that names it, and it
// serves its tools to whoever has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    /// The digest of the Jev agent image whose agents sign in from
    /// this keyring, as `sha256:…`. A different digest is a different
    /// keyring, with a key of its own.
    pub jev_agent_digest: String,
}
