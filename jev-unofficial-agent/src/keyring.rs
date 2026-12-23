//! The agent's keyring: as it declares it, and as it asks it.
//!
//! The keyring is the tool the agent declares, a container beside it
//! and shared with every agent of the same image, which holds what
//! a run signs in to TypeSafe with: one API key. The agent
//! declares it at its registration ([`declare`]), asks it at the
//! start of every run for the key ([`credentials`]), and tells it
//! what became of the run on it ([`report`]). Both are requests on the keyring's API,
//! through the civilization.

use std::sync::OnceLock;

use diverge_sdk::container_proxy::inside::Client;
use diverge_sdk::civilization::endpoints::tools::api;
use diverge_sdk::civilization::endpoints::tools::api::server::response::Frame;
use diverge_sdk::civilization::reference;
use diverge_sdk::shared::canonical;
use diverge_sdk::shared::containers::api::request::Head;
use diverge_sdk::shared::containers::dependencies::Template;
use diverge_sdk::shared::containers::request::{Image, Reference};
use diverge_sdk::shared::permission::{Grant, tools};
use diverge_sdk::wire::client::handle::Handle;
use futures_util::StreamExt as _;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use tokio::sync::Mutex;


/// Diverge's own registry, as an image reference names it.
const REGISTRY: &str = "registry.diverge.network";

/// Where the keyring's releases are published there.
const REPOSITORY: &str = "ronald/jev-unofficial-keyring";

/// The keyring this agent is for: the digest of the release of
/// `jev-unofficial-keyring` it was built against, every platform of
/// it. It is the agent's own to state, and no argument: an agent's
/// image and its keyring's are released as a pair, the keyring first,
/// and this is set to what that release published before the agent
/// is released. Version 1.0.2.
const KEYRING_DIGEST: &str = "sha256:f707ab8737ed249a72e4e089bd5284807d8c151cae40b1683507e814c20874fe";

/// The tool template the agent declares: the keyring's image, with
/// nothing beyond what the image needs, no mount, and as its one
/// argument the digest of the agent's own image, `own`, which the
/// agent is told at its registration.
///
/// The keyring is of scope `template`, so every agent that has it
/// with the same argument shares one: every agent of this image,
/// whatever its template. That is what makes the credentials in it
/// shared. An agent of another image declares another.
///
/// The keyring's image is [`KEYRING_DIGEST`], named with where its
/// release is published, [`REGISTRY`] and [`REPOSITORY`]: so any
/// provider that pulls from Diverge's registry fetches it by its
/// digest.
fn dependency(own: &Image) -> Template {
    Template {
        image: Image { digest: KEYRING_DIGEST.to_owned(), references: vec![Reference { registry: REGISTRY.to_owned(), name: REPOSITORY.to_owned() }] },
        extra_memory: 0,
        extra_disk: 0,
        arguments: json!({ "jev_agent_digest": own.digest }),
        provider: None,
        fuse_file_mounts: Vec::new(),
        fuse_directory_mounts: Vec::new(),
        agent_fuse_file_mounts: Vec::new(),
        agent_fuse_directory_mounts: Vec::new(),
        expose: Vec::new(),
    }
}

/// The keyring, as the civilization's requests name it, kept at the one
/// registration.
static KEYRING: OnceLock<reference::Tool> = OnceLock::new();

/// Declare the keyring: the template of [`dependency`], and with it
/// the name the agent asks the civilization for it by, kept for the
/// requests to come. The name is the tool template's id, as the
/// civilization makes it: the lowercase hexadecimal SHA-256 of the
/// canonical bytes of the template as it is hashed, its image's
/// references absent. The keyring's image is of scope `template`, so
/// the tool is its template's.
pub fn declare(own: &Image) -> Result<Template, serde_json::Error> {
    let template = dependency(own);
    let id: String = Sha256::digest(canonical::bytes(&template.hashed())?).iter().map(|byte| format!("{byte:02x}")).collect();
    let _ = KEYRING.set(reference::Tool { template: id, owner: reference::Owner::Template });
    Ok(template)
}

/// What the agent asks of the civilization: `api` over the tools it has,
/// which is how it reaches its keyring's API.
pub fn permissions() -> Vec<Grant> {
    vec![Grant::Tools(tools::Permission::Over { actions: vec![tools::Over::Api], within: tools::Within::Attached })]
}

/// The path of the keyring's credentials.
const CREDENTIALS: &str = "/api/credentials";

/// The path of the keyring's reports.
const REPORTS: &str = "/api/reports";

/// The most of an answer's body that is read.
const MOST: usize = 4 * 1024 * 1024;

/// The proxy beside the program, which the civilization is dialled through.
fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(Client::new)
}

/// The connection to the civilization: dialled on first use, kept, and
/// dialled again when a request finds it gone.
static HANDLE: Mutex<Option<Handle>> = Mutex::const_new(None);

/// The connection held, or a new one dialled.
async fn handle() -> Result<Handle, String> {
    let mut held = HANDLE.lock().await;
    if let Some(handle) = held.as_ref() {
        return Ok(handle.clone());
    }
    let handle = client().civilization().await.map_err(|error| error.to_string())?;
    *held = Some(handle.clone());
    Ok(handle)
}

/// Forget the held connection, so the next request dials again.
async fn forget() {
    *HANDLE.lock().await = None;
}

/// One request on the keyring's API: a `POST` at `path` with the JSON
/// `body`, through the civilization, which tells the keyring who asks. What
/// is returned is the answer's status and its body; or, where the
/// keyring was not reached at all, why.
async fn post(path: &str, body: &serde_json::Value) -> Result<(u16, Vec<u8>), String> {
    let Some(keyring) = KEYRING.get() else {
        return Err("the agent is not registered, so it has no keyring yet".to_owned());
    };
    let body = body.to_string().into_bytes();
    let handle = handle().await?;
    let request = api::client::request::Frame {
        tool: keyring.clone(),
        head: Head {
            method: "POST".to_owned(),
            path: path.to_owned(),
            headers: vec![("content-type".to_owned(), "application/json".to_owned()), ("content-length".to_owned(), body.len().to_string())],
        },
        relay: None,
    };
    let (mut answers, way) = match api::client::execute::execute(&handle, &request).await {
        Ok(opened) => opened,
        Err(error) => {
            // The next request dials again.
            forget().await;
            return Err(error.to_string());
        }
    };
    if way.body(&body).await.is_err() || way.end().await.is_err() {
        forget().await;
        return Err("the connection to the civilization was lost".to_owned());
    }
    let status = match answers.next().await {
        Some(Ok(Frame::Head(head))) => head.status,
        Some(Ok(Frame::NotFound)) => return Err("the civilization finds no keyring of this agent's".to_owned()),
        Some(Ok(Frame::Forbidden)) => return Err("the agent may not reach its keyring".to_owned()),
        Some(Ok(Frame::NoApi)) => return Err("the keyring's image declares no API".to_owned()),
        Some(Ok(Frame::Error(error))) => return Err(error.0.to_string()),
        Some(Ok(Frame::Body(_))) => return Err("the keyring answered a body before a head".to_owned()),
        Some(Err(error)) => return Err(error.to_string()),
        None => return Err("the keyring did not answer".to_owned()),
    };
    let mut answer: Vec<u8> = Vec::new();
    while let Some(Ok(Frame::Body(bytes))) = answers.next().await {
        answer.extend_from_slice(&bytes);
        if answer.len() > MOST {
            return Err("the keyring's answer is too long".to_owned());
        }
    }
    Ok((status, answer))
}

/// What the keyring answers a run's question with.
#[derive(Deserialize)]
struct Answered {
    credentials: Vec<Credential>,
}

/// Which kind of credential one is, as the keyring names it: there
/// is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The TypeSafe API key.
    TypesafeApiKey,
}

/// One credential, as the keyring hands a run it.
#[derive(Clone, Deserialize)]
pub struct Credential {
    /// Which kind it is.
    pub kind: Kind,
    /// Its id in the keyring, which a report names it by.
    pub id: i64,
    /// The credential itself.
    pub credential: String,
}

/// The credentials a run on `model` is to try, in the order to try
/// them: the keyring's to say. Asked at the start of every run. There
/// is at most one, the API key, and an empty list is the keyring
/// holding none.
pub async fn credentials(model: &str) -> Result<Vec<Credential>, String> {
    let (status, answer) = post(CREDENTIALS, &json!({ "model": model })).await?;
    if status != 200 {
        return Err(format!("the keyring refused, {status}: {}", String::from_utf8_lossy(&answer)));
    }
    serde_json::from_slice::<Answered>(&answer).map(|answered| answered.credentials).map_err(|error| format!("the keyring's answer does not read: {error}"))
}

/// What became of one credential a run tried, as the keyring takes
/// it.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Which kind of credential it is on.
    pub kind: Kind,
    /// The credential's id.
    pub id: i64,
    /// The agent's model.
    pub model: String,
    /// How it ended.
    pub status: Status,
    /// With a failure, whether the run had answered anything before
    /// it failed: never, since a decision is answered whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial: Option<bool>,
}

/// How a run on a credential ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The credential worked.
    Success,
    /// The credential was refused.
    AuthorizationFailure,
    /// TypeSafe limited the account: too many requests, or too many
    /// tokens.
    UsageLimited,
}

/// Tell the keyring what became of one credential. The rules:
///
/// 1. **It is tried once.** A report that does not get through is
///    not sent again.
/// 2. **Whether it got through changes nothing.** What is lost is a
///    line of the key's history. So nothing is returned.
/// 3. **It is the last thing a run does**, when everything else of it
///    is done.
pub async fn report(report: Report) {
    if let Ok(body) = serde_json::to_value(&report) {
        let _ = post(REPORTS, &body).await;
    }
}
