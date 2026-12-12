//! The `jev` agent, as a container.
//!
//! The program an agent container runs for a Jev agent: an HTTP server
//! on the container's loopback, at the port the SDK's
//! [`diverge_sdk::container_proxy::inside::port()`] names, that the
//! proxy beside it forwards the provider's asks to.
//!
//! The rules:
//!
//! 1. **It answers structured decisions, and nothing else.** `POST
//!    /run` on one decision puts it to TypeSafe's Jev: see
//!    [`jev`]. A run on chat messages, or on nothing, is refused, as
//!    the image's document says it would be.
//! 2. **A run is three chunks at most**, as server-sent events: the
//!    decision, said back, which is its delivery; a notification of
//!    the model that answered and what it counted; and the answers.
//!    Then the stream ends.
//! 3. **What fails before the stream is a status and a reason**:
//!    arguments that are no agent's, a decision Jev would not take, a
//!    keyring that does not answer or holds no key.
//! 4. **What fails after it is a fatal notification**, with what Jev
//!    said, and then the stream's end.
//! 5. **One run at a time**, the lock held for exactly the stream's
//!    life. Nothing is enqueued onto a run: a decision is alone.
//! 6. **It keeps nothing.** A decision is answered from what it
//!    carries, so the agent has no history and no database.
//! 7. **Its key is its keyring's**, asked for at the start of every
//!    run, and the keyring is told how the run on it ended: see
//!    [`keyring`].
//! 8. **`--schema`**, the program's one argument, prints the JSON
//!    Schema of the `arguments` this image accepts, which is the
//!    `schema` of its document.
//!
//! The proxy is not part of this image: the host injects it at
//! runtime, and it may not be up at all until a request comes. So the
//! server binds and waits, and the first thing to touch the proxy is
//! `POST /run` itself.

mod agent;
mod claim;
mod jev;
mod keyring;
mod registration;

use std::convert::Infallible;
use std::io::Write as _;

use axum::Json;
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use diverge_sdk::container_proxy::inside::agent::run;
use diverge_sdk::container_proxy::inside::register;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::provider::endpoints::containers::agents::run::server::response::{AgenticLoopChunk, NotificationChunk, StructuredDecisionsResponseChunk, UserStructuredDecisionsChunk};
use futures_util::Stream;
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::claim::Claim;

/// A refusal: the status, and a JSON reason.
type Refusal = (StatusCode, Json<Value>);

/// The program: the server, or, on `--schema`, the schema. Rule 8.
///
/// Exactly `--schema` prints the JSON Schema of [`Agent`] on stdout
/// and exits 0; no argument is the server, for the container's life;
/// anything else is a usage line on stderr and exit 2.
fn main() {
    let mut arguments = std::env::args_os().skip(1);
    match (arguments.next(), arguments.next()) {
        (None, None) => {}
        (Some(argument), None) if argument == "--schema" => return schema(),
        _ => {
            let _ = writeln!(std::io::stderr(), "usage: jev-unofficial-agent [--schema]");
            std::process::exit(2);
        }
    }
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("the runtime could not be built");
    runtime.block_on(serve());
}

/// `--schema`: the JSON Schema of [`Agent`], pretty-printed on stdout
/// with a trailing newline. A failure is said on stderr, and the exit
/// is 1: never a partial schema passed off as the answer.
fn schema() {
    let text = match serde_json::to_string_pretty(&schemars::schema_for!(Agent)) {
        Ok(text) => text,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = writeln!(std::io::stdout(), "{text}") {
        let _ = writeln!(std::io::stderr(), "{error}");
        std::process::exit(1);
    }
}

/// The server, for the container's life. Bound on the loopback: the
/// proxy is the only thing that dials it, and the proxy is beside it.
async fn serve() {
    let app = axum::Router::new().route("/register", axum::routing::post(register)).route("/run", axum::routing::post(run)).route("/enqueue", axum::routing::post(enqueue));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", diverge_sdk::container_proxy::inside::port())).await.expect("the port could not be bound");
    axum::serve(listener, app).await.expect("the server stopped unexpectedly");
}

/// Why a run was refused, as its reason: a kind, and words.
fn refused(status: StatusCode, kind: &str, error: impl Into<Value>) -> Refusal {
    (status, Json(json!({ "kind": kind, "error": error.into() })))
}

/// `POST /run`: one decision, put to Jev. Rules 1 to 5 and 7.
async fn run(Json(request): Json<run::request::Request>) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, Refusal> {
    // Rule 1, before anything is claimed, so nothing is to undo.
    let decision = match request {
        run::request::Request::StructuredDecisions(decision) => decision,
        run::request::Request::Chat { .. } => return Err(refused(StatusCode::BAD_REQUEST, "content", "this agent answers structured decisions, and takes no chat")),
        run::request::Request::Autonomous => return Err(refused(StatusCode::BAD_REQUEST, "autonomous", "this agent never asks for a run of its own")),
    };
    let Some(agent) = registration::registered() else {
        return Err(refused(StatusCode::CONFLICT, "unregistered", "no agent has been registered"));
    };
    // Rule 5.
    let Some(claim) = Claim::take() else {
        return Err(refused(StatusCode::CONFLICT, "busy", "a run is in progress"));
    };
    // Rule 3: what Jev would not take is said before anything is asked.
    let asked = jev::asked(&agent, &decision).map_err(|why| refused(StatusCode::BAD_REQUEST, "content", why))?;
    // Rule 7.
    let credential = match keyring::credentials(&agent.model).await {
        Ok(credentials) => credentials.into_iter().next(),
        Err(error) => return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "keyring", error)),
    };
    let Some(credential) = credential else {
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "credentials", "the keyring holds no TypeSafe API key: set one in it"));
    };
    Ok(Sse::new(async_stream::stream! {
        // The lock lives here now: it drops when the stream does.
        let _claim = claim;
        // Rule 2: the decision, said back, is its delivery.
        yield Ok(event(&AgenticLoopChunk::UserStructuredDecisions(UserStructuredDecisionsChunk { r#type: Default::default(), decision, meta: None })));
        match jev::ask(jev::BASE, &credential.credential, &agent, &asked).await {
            Ok(said) => {
                yield Ok(event(&notification(json!({ "kind": "jev", "model": said.model, "usage": said.usage }), false)));
                yield Ok(event(&AgenticLoopChunk::StructuredDecisionsResponse(StructuredDecisionsResponseChunk { r#type: Default::default(), decisions: said.answers, meta: None })));
                reported(&credential, &agent.model, None).await;
            }
            // Rule 4.
            Err(error) => {
                yield Ok(event(&notification(error.message(), true)));
                reported(&credential, &agent.model, Some(&error)).await;
            }
        }
    }))
}

/// What a failure is, as far as the key goes: the key refused, the
/// account limited, or neither. Read from the status TypeSafe gives,
/// never from an error's wording: `401` is the key refused, and `429`,
/// once it has been waited on as often as it is, is the account
/// limited.
fn status(error: &jev::Error) -> Option<keyring::Status> {
    match error {
        jev::Error::Status { code: 401, .. } => Some(keyring::Status::AuthorizationFailure),
        jev::Error::Status { code: 429, .. } => Some(keyring::Status::UsageLimited),
        _ => None,
    }
}

/// Tell the keyring what became of the run on `credential`, and wait
/// for it: the last thing a run does. Rule 7. A run that ended with
/// no error is a `success`; one that failed for the key is told as
/// that; one that failed for anything else is not told, since the key
/// was not at fault. A failure is never partial: a decision is
/// answered whole or not at all.
async fn reported(credential: &keyring::Credential, model: &str, error: Option<&jev::Error>) {
    let (status, partial) = match error {
        None => (keyring::Status::Success, None),
        Some(error) => match status(error) {
            Some(status) => (status, Some(false)),
            None => return,
        },
    };
    keyring::report(keyring::Report { kind: credential.kind, id: credential.id, model: model.to_owned(), status, partial }).await;
}

/// `POST /register`: the `arguments`, the agent, once, for the
/// container's life.
///
/// A value this image will not take is `400`; an agent already
/// registered is `409`, whatever the second carries. `200`, with the
/// agent's keyring passed back as what it depends on, and the grant
/// to reach the keyring's API, is the agent held.
async fn register(Json(request): Json<register::request::Request>) -> Result<(StatusCode, Json<Response>), Refusal> {
    let agent = match serde_json::from_value::<Agent>(request.arguments).map_err(|error| error.to_string()).and_then(Agent::checked) {
        Ok(agent) => agent,
        Err(error) => return Err(refused(StatusCode::BAD_REQUEST, "agent", error)),
    };
    let keyring = match keyring::declare(&request.image) {
        Ok(keyring) => keyring,
        Err(error) => return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "keyring", error.to_string())),
    };
    match registration::register(agent) {
        Ok(()) => Ok((StatusCode::OK, Json(Response { dependencies: vec![keyring], permissions: keyring::permissions() }))),
        Err(_) => Err(refused(StatusCode::CONFLICT, "registered", "the agent is registered, and it never changes")),
    }
}

/// `POST /enqueue`: refused. Rule 5: a decision is alone in its run,
/// and this agent takes no chat, so there is never a run to add to.
/// The answer is the one the proxy keeps a batch on: `409`
/// `{"kind":"closed"}`.
async fn enqueue() -> Refusal {
    refused(StatusCode::CONFLICT, "closed", "this agent's runs take nothing more: each is one structured decision")
}

/// One chunk, as the event that carries it: its JSON as the data.
///
/// Plain data never fails to serialize, so a chunk that does names a
/// bug; it goes out as a fatal notification saying so, since the
/// stream has no other way to speak.
fn event(chunk: &AgenticLoopChunk) -> Event {
    match serde_json::to_string(chunk) {
        Ok(data) => Event::default().data(data),
        Err(error) => {
            let fatal = notification(json!({ "kind": "chunk", "error": format!("a chunk would not serialize: {error}") }), true);
            Event::default().data(serde_json::to_string(&fatal).unwrap_or_default())
        }
    }
}

/// A notification chunk, its fatality the caller's verdict.
fn notification(message: Value, is_fatal: bool) -> AgenticLoopChunk {
    AgenticLoopChunk::Notification(NotificationChunk { r#type: Default::default(), is_fatal, message, meta: None })
}

#[cfg(test)]
mod tests {
    use diverge_sdk::shared::containers::info::Document;

    use super::*;

    /// The image's document, as it is copied into the image.
    const DOCUMENT: &str = include_str!("../.diverge/DIVERGE.md");

    #[test]
    fn the_document_agrees_with_the_program() {
        // What the provider reads the image by: an agent's, that takes
        // no chat, and answers structured decisions with images.
        let Document::Agent(agent) = Document::parse(DOCUMENT, false).expect("the document parses") else { panic!("the document is an agent's") };
        let stated = serde_json::to_value(&agent).expect("JSON");
        assert_eq!((stated["name"].clone(), stated["mode"].clone()), (json!("jev-unofficial-agent"), json!("lazy")));
        assert!(agent.chat.is_false() && !agent.structured_decisions.is_false());
        let images = json!({ "image": true, "audio": false, "file": false });
        assert_eq!(stated["structured_decisions"], json!({ "prompt_modalities": images, "instruction_modalities": images, "choice_modalities": images }));
        assert_eq!((stated["memory"].clone(), stated["disk"].clone()), (json!(100_663_296u64), json!(268_435_456u64)));
        // Its `schema` is the program's, so the two cannot disagree.
        assert_eq!(stated["schema"], serde_json::to_value(schemars::schema_for!(Agent)).expect("JSON"));
    }

    #[test]
    fn only_the_keys_own_failures_are_told_to_the_keyring() {
        let refused = |code: u16| jev::Error::Status { code, body: String::new() };
        assert_eq!(status(&refused(401)), Some(keyring::Status::AuthorizationFailure));
        assert_eq!(status(&refused(429)), Some(keyring::Status::UsageLimited));
        for other in [refused(400), refused(422), refused(529), jev::Error::Reach("no network".to_owned())] {
            assert_eq!(status(&other), None, "{other:?}");
        }
    }
}
