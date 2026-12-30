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
//! 2. **A run takes decisions while it is open.** The one it began
//!    with, and each `POST /enqueue` hands it, are put to Jev at once,
//!    beside one another. Each has, as server-sent events: the
//!    decision, said back when the run takes it, which is its
//!    delivery; each time Jev says to wait, a notification of what it
//!    said and for how long; once Jev has answered, a notification of the model
//!    that answered and what it counted; and the answers, under the
//!    decision's key. Decisions finish in whatever order Jev answers.
//! 3. **What fails before the stream is a status and a reason**:
//!    arguments that are no agent's, a decision Jev would not take, a
//!    keyring that does not answer or holds no key. A decision Jev
//!    would not take is refused at `POST /enqueue` the same.
//! 4. **What fails after it is the decision's own**: a notification,
//!    not fatal, with what Jev said, under the decision's key. Once
//!    the run ends, one fatal notification names every decision left
//!    unanswered.
//! 5. **One run at a time**, the lock held for exactly the stream's
//!    life. The run ends at its last look: once no decision is with
//!    Jev, under the lock every `POST /enqueue` takes, it takes a
//!    decision still queued, or closes. A `POST /enqueue` after the
//!    close, or to no run, is `409` `{"kind":"closed"}`, and the proxy
//!    starts the next run with it. A chat is refused.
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
use diverge_sdk::container_proxy::inside::agent::{enqueue, run};
use diverge_sdk::container_proxy::inside::register;
use diverge_sdk::provider::endpoints::containers::agents::run::server::response::{AgenticLoopChunk, NotificationChunk, StructuredDecisionsResponseChunk, UserStructuredDecisionsChunk};
use diverge_sdk::shared::containers::structured_decisions::Decision;
use futures_util::stream::FuturesUnordered;
use futures_util::{Stream, StreamExt as _};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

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
    let app = axum::Router::new()
        .route("/register", axum::routing::post(register))
        .route("/run", axum::routing::post(run))
        .route("/enqueue", axum::routing::post(enqueue))
        // No limit here: the civilization's own, 64 MiB for each message, is
        // the only one, and the proxy joins those that wait into one request.
        .layer(axum::extract::DefaultBodyLimit::disable());
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", diverge_sdk::container_proxy::inside::port())).await.expect("the port could not be bound");
    axum::serve(listener, app).await.expect("the server stopped unexpectedly");
}

/// Why a run was refused, as its reason: a kind, and words.
fn refused(status: StatusCode, kind: &str, error: impl Into<Value>) -> Refusal {
    (status, Json(json!({ "kind": kind, "error": error.into() })))
}

/// Where `POST /enqueue` hands the open run its decisions, each as Jev
/// is asked it: `None` while no run is open. Rule 5.
static OPEN: Mutex<Option<UnboundedSender<(Decision, jev::Asked)>>> = Mutex::const_new(None);

/// `POST /run`: decisions, put to Jev. Rules 1 to 5 and 7.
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
    let credential = match keyring::credentials(&agent.keyring, &agent.model).await {
        Ok(credentials) => credentials.into_iter().next(),
        Err(error) => return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "keyring", error)),
    };
    let Some(credential) = credential else {
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "credentials", "the keyring holds no TypeSafe API key: set one in it"));
    };
    let (queue, mut queued) = unbounded_channel();
    // Each time Jev says to wait, under the decision's key.
    let (waiting, mut waits) = unbounded_channel::<(String, jev::Wait)>();
    *OPEN.lock().await = Some(queue);
    Ok(Sse::new(async_stream::stream! {
        // The lock lives here now: it drops when the stream does.
        let _claim = claim;
        let mut working = FuturesUnordered::new();
        let mut unanswered: Vec<String> = Vec::new();
        let mut next = Some((decision, asked));
        loop {
            // Rule 2: a decision taken is said back, which is its
            // delivery, and put to Jev.
            if let Some((decision, asked)) = next.take() {
                let key = decision.key.clone();
                yield Ok(event(&AgenticLoopChunk::UserStructuredDecisions(UserStructuredDecisionsChunk { r#type: Default::default(), decision, meta: None })));
                let (credential, agent) = (&credential, &agent);
                let waiting = waiting.clone();
                working.push(async move {
                    let waits = |wait| {
                        let _ = waiting.send((key.clone(), wait));
                    };
                    let said = jev::ask(jev::BASE, &credential.credential, agent, &asked, waits).await;
                    (key, said)
                });
            }
            if working.is_empty() {
                // Rule 5: the last look.
                let mut open = OPEN.lock().await;
                match queued.try_recv() {
                    Ok(taken) => next = Some(taken),
                    Err(_) => {
                        *open = None;
                        break;
                    }
                }
                continue;
            }
            // A wait is said before the answer it was for.
            let finished = tokio::select! {
                biased;
                Some((key, wait)) = waits.recv() => {
                    let mut message = wait.message();
                    message["key"] = Value::String(key);
                    yield Ok(event(&notification(message, false)));
                    if wait.newly_limited {
                        reported(&agent, &credential, keyring::Status::UsageLimited).await;
                    }
                    None
                }
                Some(taken) = queued.recv() => {
                    next = Some(taken);
                    None
                }
                Some(finished) = working.next() => Some(finished),
            };
            let Some((key, said)) = finished else { continue };
            match said {
                Ok(said) => {
                    yield Ok(event(&notification(json!({ "kind": "jev", "key": key, "model": said.model, "usage": said.usage }), false)));
                    yield Ok(event(&AgenticLoopChunk::StructuredDecisionsResponse(StructuredDecisionsResponseChunk { r#type: Default::default(), key: Some(key), decisions: said.answers, meta: None })));
                    reported(&agent, &credential, keyring::Status::Success).await;
                }
                // Rule 4.
                Err(error) => {
                    let mut message = error.message();
                    message["key"] = Value::String(key.clone());
                    yield Ok(event(&notification(message, false)));
                    if let Some(status) = told(&error) {
                        reported(&agent, &credential, status).await;
                    }
                    unanswered.push(key);
                }
            }
        }
        // Rule 4: the run's end names what it could not answer.
        if !unanswered.is_empty() {
            yield Ok(event(&notification(json!({ "kind": "unanswered", "keys": unanswered }), true)));
        }
    }))
}

/// What a failure is told to the keyring as, where it is the key's or
/// the account's: read from the status TypeSafe gives, never from an
/// error's wording. An account limited is told once for a decision, so
/// not where a wait before has told it.
fn told(error: &jev::Error) -> Option<keyring::Status> {
    match error {
        jev::Error::Status { code: 401, .. } => Some(keyring::Status::AuthorizationFailure),
        jev::Error::Wait(jev::Wait { newly_limited: true, .. }) => Some(keyring::Status::UsageLimited),
        _ => None,
    }
}

/// Tell the keyring what became of a decision put to Jev on
/// `credential`, and wait for it. Rule 7. One that was answered is a
/// `success`; one that failed for the key is an `authorization_failure`;
/// one Jev says to wait with, for the account is limited, is
/// `usage_limited`, once, and is told again if it is answered; one that
/// failed for anything else is not told, since the key was not at
/// fault. A failure is never partial: a decision is answered whole or
/// not at all.
async fn reported(agent: &Agent, credential: &keyring::Credential, status: keyring::Status) {
    let partial = (status != keyring::Status::Success).then_some(false);
    keyring::report(&agent.keyring, keyring::Report { kind: credential.kind, id: credential.id, model: agent.model.clone(), status, partial }).await;
}

/// `POST /register`: the `arguments`, the agent, once, for the
/// container's life.
///
/// A value this image will not take is `400`; an agent already
/// registered is `409`, whatever the second carries. `204` is the agent
/// held.
async fn register(Json(request): Json<register::request::Request>) -> Result<StatusCode, Refusal> {
    let agent = match serde_json::from_value::<Agent>(request.arguments).map_err(|error| error.to_string()).and_then(Agent::checked) {
        Ok(agent) => agent,
        Err(error) => return Err(refused(StatusCode::BAD_REQUEST, "agent", error)),
    };
    match registration::register(agent) {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(_) => Err(refused(StatusCode::CONFLICT, "registered", "the agent is registered, and it never changes")),
    }
}

/// `POST /enqueue`: a decision joins the open run. Rules 1, 3 and 5.
async fn enqueue(Json(request): Json<enqueue::request::Request>) -> Result<StatusCode, Refusal> {
    let decision = match request {
        enqueue::request::Request::StructuredDecisions(decision) => decision,
        enqueue::request::Request::Chat { .. } => return Err(refused(StatusCode::BAD_REQUEST, "content", "this agent answers structured decisions, and takes no chat")),
    };
    // No run is open before the registration.
    let Some(agent) = registration::registered() else {
        return Err(closed());
    };
    let asked = jev::asked(&agent, &decision).map_err(|why| refused(StatusCode::BAD_REQUEST, "content", why))?;
    match OPEN.lock().await.as_ref() {
        Some(open) if open.send((decision, asked)).is_ok() => Ok(StatusCode::NO_CONTENT),
        _ => Err(closed()),
    }
}

/// The answer the proxy keeps a decision on, and starts the next run
/// with: `409` `{"kind":"closed"}`.
fn closed() -> Refusal {
    (StatusCode::CONFLICT, Json(json!({ "kind": "closed" })))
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

    /// Rules 1 and 5: a chat is refused, and a decision finds no run
    /// open before the registration.
    #[tokio::test]
    async fn enqueue_refuses_chat_and_finds_no_run() {
        let chat = serde_json::from_value(json!({ "type": "chat", "messages": [] })).expect("a chat");
        assert_eq!(enqueue(Json(chat)).await.expect_err("a chat").0, StatusCode::BAD_REQUEST);
        let decision = serde_json::from_value(json!({ "type": "structured_decisions", "key": "k", "content": [], "questions": [] })).expect("a decision");
        let (status, Json(said)) = enqueue(Json(decision)).await.expect_err("no run");
        assert_eq!((status, said), (StatusCode::CONFLICT, json!({ "kind": "closed" })));
    }

    #[test]
    fn only_the_keys_own_failures_are_told_to_the_keyring() {
        let refused = |code: u16| jev::Error::Status { code, body: String::new() };
        assert_eq!(told(&refused(401)), Some(keyring::Status::AuthorizationFailure));
        let wait = |newly_limited| jev::Error::Wait(jev::Wait { code: 429, body: String::new(), pause: std::time::Duration::from_secs(9), newly_limited });
        assert_eq!((told(&wait(true)), told(&wait(false))), (Some(keyring::Status::UsageLimited), None));
        for other in [refused(400), refused(422), refused(500), jev::Error::Reach("no network".to_owned())] {
            assert_eq!(told(&other), None, "{other:?}");
        }
    }
}
