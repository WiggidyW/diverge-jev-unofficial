//! The keyring's two tools.
//!
//! One sets the TypeSafe API key. One lists the runs made on it.
//! Nothing here returns a credential: the API key is never read back.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::server::State;

/// `set_typesafe_api_key`: the tool's name.
pub const SET_TYPESAFE_API_KEY: &str = "set_typesafe_api_key";

/// `set_typesafe_api_key`, as `tools/list` states it.
pub const SET_TYPESAFE_API_KEY_DESCRIPTION: &str = "Set the TypeSafe API key the Jev agents sign in with, in place \
of any that was set before. The key is kept, and is never returned by any tool. The runs of the key it replaces are deleted \
with it, for good.";

/// `list_typesafe_api_key_runs`: the tool's name.
pub const LIST_TYPESAFE_API_KEY_RUNS: &str = "list_typesafe_api_key_runs";

/// `list_typesafe_api_key_runs`, as `tools/list` states it.
pub const LIST_TYPESAFE_API_KEY_RUNS_DESCRIPTION: &str = "List the runs made on the TypeSafe API key that is set now, \
newest first, at most `limit` of them. Each run has its `index`, when it began as `at`, and its `status`: `success`, \
`authorization_failure`, where the key was refused, or `usage_limited`, where TypeSafe limited the account. A failure also \
has `partial`: true where the run had gone some way before it failed, false where it failed up front. To read further back, \
give the `index` of the oldest run you have as `before_index`.";

/// The most runs one call lists.
const MOST: u32 = 1000;

/// `set_typesafe_api_key`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTypesafeApiKey {
    /// The TypeSafe API key. Not empty.
    pub typesafe_api_key: String,
}

/// `list_typesafe_api_key_runs`'s parameters.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTypesafeApiKeyRuns {
    /// The most runs to list: at least 1, and at most 1000.
    #[schemars(range(min = 1, max = 1000))]
    pub limit: u32,
    /// List only runs older than the run of this index. Absent
    /// lists from the newest.
    #[serde(default)]
    pub before_index: Option<i64>,
}

/// What a tool with nothing to say answers: an empty object.
#[derive(Debug, Clone, Serialize)]
pub struct Done {}

/// `list_typesafe_api_key_runs`'s answer.
#[derive(Debug, Clone, Serialize)]
pub struct Runs {
    /// The runs, newest first.
    pub runs: Vec<Run>,
}

/// One run, as it is listed.
#[derive(Debug, Clone, Serialize)]
pub struct Run {
    /// Its index: a number that tells it from every other run, and
    /// grows with time. It is no id: ids are the credentials'.
    pub index: i64,
    /// When it began, RFC 3339, in UTC.
    pub at: String,
    /// How it ended: `success`, `authorization_failure` or
    /// `usage_limited`.
    pub status: String,
    /// For a failure, whether the run had gone some way before it
    /// failed: `false` is a failure up front. Absent for a success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial: Option<bool>,
}

/// Set the API key.
pub async fn set_typesafe_api_key(state: &State, parameters: SetTypesafeApiKey) -> Result<Done, Failure> {
    if parameters.typesafe_api_key.is_empty() {
        return Err(Failure::Empty("typesafe_api_key"));
    }
    state.store.set_api_key(state.civilization.client(), &parameters.typesafe_api_key).await?;
    Ok(Done {})
}

/// List the runs of the API key that is set now.
pub async fn list_typesafe_api_key_runs(state: &State, parameters: ListTypesafeApiKeyRuns) -> Result<Runs, Failure> {
    if parameters.limit == 0 || parameters.limit > MOST {
        return Err(Failure::Parameters(format!("`limit` is at least 1 and at most {MOST}")));
    }
    let listed = state.store.runs(state.civilization.client(), parameters.before_index, i64::from(parameters.limit)).await?;
    Ok(Runs { runs: listed.into_iter().map(|run| Run { index: run.index, at: run.at, status: run.status, partial: run.partial }).collect() })
}
