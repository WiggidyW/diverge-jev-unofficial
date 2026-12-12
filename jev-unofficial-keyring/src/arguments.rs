//! What the tool takes as its arguments.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The arguments the tool is made with.
///
/// The tool holds the credential the Jev agent signs in with:
/// one TypeSafe API key. It is a dependency
/// tool, one for every agent that declares it with the same
/// arguments, and it serves its tools to whoever declares it; except
/// that an agent of the Jev agent's own image is served them only
/// where its template says it may be. See [`caller`](crate::caller).
///
/// A Jev agent declares the tool itself, and gives its own image's
/// digest, which it is told at its registration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    /// The image of the Jev agent: its manifest digest,
    /// `<algorithm>:<hex>`. An agent of this image is served the
    /// tool's tools only where its template's `keyring_manager` is
    /// `true`. Every other caller is served them.
    pub jev_agent_digest: String,
}
