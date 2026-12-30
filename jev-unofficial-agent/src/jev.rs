//! Jev, TypeSafe's model, as a structured decision is put to it.
//!
//! Jev answers typed questions about a state with probabilities, and
//! writes no text. A Diverge structured decision is the same thing by
//! another name, so one becomes the other with nothing made up.
//!
//! The rules:
//!
//! 1. **The decision's content is Jev's `state`**, and each question's
//!    instructions are that question's `instructions`.
//! 2. **Content is said as it is**: one part is a string, and several
//!    are an array of strings, in order. Text is its text, a resource
//!    of text is its text, and a link is its name and its address. An
//!    image is a reference to an asset, which is where Jev takes one.
//!    Content of no part is the empty string.
//! 3. **A noul is Jev's `noul`**, with no criteria.
//! 4. **A choice is Jev's `choice`**: its criteria are the options, by
//!    value, each with its description or with nothing. Jev takes 255
//!    at most.
//! 5. **A score is Jev's `score`**: its criteria are the levels, in
//!    order. Jev takes 2 to 10.
//! 6. **A question's id is not sent.** Jev keys its answers by the ids
//!    it is given and shows the model none of them, so each question
//!    is given its place in the decision, and its answer is said under
//!    its own id.
//! 7. **An answer is Jev's probabilities, and nothing made of them**:
//!    a noul's one number, a choice's by option, a score's by level.
//!    What Jev makes of them itself, its pick, its score and its
//!    confidence, is not passed on: the civilization computes its own.
//! 8. **An image is PNG or JPEG**, and is taken only where the agent's
//!    arguments opt in to images. What else a decision carries beside
//!    text, the image's document says is not taken, and is refused.
//! 9. **What Jev would not take is refused before it is asked**, in
//!    words that say which question and why.
//! 10. **Jev saying to wait is waited on**: a `429` or a `529` is asked
//!     again, each time after what its `retry-after` says, or, where it
//!     says nothing, after a pause that doubles up to [`LONGEST`]. A
//!     decision waits for the agent's `max_wait_seconds` at most, in
//!     all: a wait that would go past it is not begun, and fails it.

use std::time::{Duration, SystemTime};

use diverge_sdk::shared::containers::structured_decisions::{Answer, Decision, Question};
use indexmap::IndexMap;
use rmcp::model::{ContentBlock, ResourceContents};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};

use crate::agent::Agent;

/// TypeSafe's API.
pub const BASE: &str = "https://api.typesafe.ai";

/// Where a decision is put.
const PATH: &str = "/v1/systemone";

/// How many options a choice of Jev's has at most: rule 4.
const OPTIONS: usize = 255;

/// How many levels a score of Jev's has at most: rule 5.
const LEVELS: usize = 10;

/// The longest pause before asking again where Jev does not say how
/// long to wait: rule 10.
const LONGEST: Duration = Duration::from_secs(30);

/// The least one wait is, so a wait of no length is not asked again
/// without end: rule 10.
const LEAST: Duration = Duration::from_secs(1);

/// The most of a refusal's body that is kept.
const MOST: usize = 2000;

/// What one question's answer is read as.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// A noul.
    Noul,
    /// A choice, with its options' values, in order.
    Choice(Vec<String>),
    /// A score, with how many levels it has.
    Score(usize),
}

/// A decision, as Jev is asked it.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// The request's body.
    pub body: Value,
    /// Whether it carries any image.
    pub images: bool,
    /// Each question's id and kind, in the decision's order: what its
    /// answer is read by.
    questions: Vec<(String, Kind)>,
}

/// The images of a request, each once, by its reference: rule 2.
#[derive(Default)]
struct Assets(Map<String, Value>);

impl Assets {
    /// The reference to an image of `kind`, whose bytes are `data` in
    /// base64: rule 8.
    fn image(&mut self, kind: Option<&str>, data: &str) -> Result<String, String> {
        let format = match kind {
            Some("image/png") => "png",
            Some("image/jpeg" | "image/jpg") => "jpeg",
            other => return Err(format!("an image of the type `{}`, where Jev takes PNG and JPEG", other.unwrap_or("none stated"))),
        };
        // One an image's own bytes make, which no text holds by chance.
        let reference: String = format!("asset-{}", Sha256::digest(data.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        self.0.entry(reference.clone()).or_insert_with(|| json!({ "type": "image", "format": format, "data_base64": data }));
        Ok(reference)
    }
}

/// Content, as Jev is told it: rule 2.
fn entry(content: &[ContentBlock], assets: &mut Assets, images: bool) -> Result<Value, String> {
    let mut parts = Vec::with_capacity(content.len());
    let pictured = |kind: Option<&str>, data: &str, assets: &mut Assets| -> Result<Value, String> {
        if !images {
            return Err("an image, and this agent's arguments do not opt in to images: `images` is not `true`".to_owned());
        }
        assets.image(kind, data).map(Value::String)
    };
    for block in content {
        parts.push(match block {
            ContentBlock::Text(text) => Value::String(text.text.clone()),
            ContentBlock::Image(image) => pictured(Some(image.mime_type.as_str()), &image.data, assets)?,
            ContentBlock::Resource(embedded) => match &embedded.resource {
                ResourceContents::TextResourceContents { text, .. } => Value::String(text.clone()),
                ResourceContents::BlobResourceContents { mime_type, blob, .. } if mime_type.as_deref().is_some_and(|kind| kind.starts_with("image/")) => pictured(mime_type.as_deref(), blob, assets)?,
                // Rule 8.
                _ => return Err("a file, which Jev does not take".to_owned()),
            },
            ContentBlock::ResourceLink(link) => Value::String(format!("{}: {}", link.name, link.uri)),
            // Rule 8.
            ContentBlock::Audio(_) => return Err("audio, which Jev does not take".to_owned()),
            _ => return Err("content of a kind this agent does not know".to_owned()),
        });
    }
    Ok(match parts.len() {
        0 => Value::String(String::new()),
        1 => parts.remove(0),
        _ => Value::Array(parts),
    })
}

/// A decision, as Jev is asked it by `agent`: rules 1 to 9.
pub fn asked(agent: &Agent, decision: &Decision) -> Result<Asked, String> {
    let mut assets = Assets::default();
    // Rule 9: what is refused says where.
    let within = |what: &str, id: &str, why: String| format!("question `{id}`: its {what} carry {why}");
    let state = entry(&decision.content, &mut assets, agent.images).map_err(|why| format!("the decision's content carries {why}"))?;
    if decision.questions.is_empty() {
        return Err("a decision has at least one question".to_owned());
    }
    let (mut said, mut questions) = (Map::new(), Vec::with_capacity(decision.questions.len()));
    for (place, question) in decision.questions.iter().enumerate() {
        let id = question.id();
        let instructions = entry(question.instructions(), &mut assets, agent.images).map_err(|why| within("instructions", id, why))?;
        let (asked, kind) = match question {
            // Rule 3.
            Question::Noul { .. } => (json!({ "type": "noul", "instructions": instructions }), Kind::Noul),
            // Rule 4.
            Question::Choice { options, .. } => {
                if options.len() < 2 || options.len() > OPTIONS {
                    return Err(format!("question `{id}`: a choice of Jev's has 2 to {OPTIONS} options, and this has {}", options.len()));
                }
                let mut criteria = Map::new();
                for option in options {
                    let description = match &option.description {
                        Some(description) => entry(description, &mut assets, agent.images).map_err(|why| within("choices", id, why))?,
                        None => Value::Null,
                    };
                    if criteria.insert(option.value.clone(), description).is_some() {
                        return Err(format!("question `{id}`: two of its options are `{}`", option.value));
                    }
                }
                let values = options.iter().map(|option| option.value.clone()).collect();
                (json!({ "type": "choice", "instructions": instructions, "criteria": criteria }), Kind::Choice(values))
            }
            // Rule 5.
            Question::Score { levels, .. } => {
                if levels.len() < 2 || levels.len() > LEVELS {
                    return Err(format!("question `{id}`: a score of Jev's has 2 to {LEVELS} levels, and this has {}", levels.len()));
                }
                let criteria = levels.iter().map(|level| entry(level, &mut assets, agent.images).map_err(|why| within("choices", id, why))).collect::<Result<Vec<Value>, String>>()?;
                (json!({ "type": "score", "instructions": instructions, "criteria": criteria }), Kind::Score(levels.len()))
            }
        };
        // Rule 6.
        said.insert(key(place), asked);
        questions.push((id.to_owned(), kind));
    }
    let images = !assets.0.is_empty();
    let mut body = json!({ "model": agent.model, "state": state, "questions": said });
    if images {
        body["assets"] = Value::Object(assets.0);
    }
    Ok(Asked { body, images, questions })
}

/// What the question at `place` is asked as: rule 6.
fn key(place: usize) -> String {
    format!("q{place}")
}

/// What Jev said of a request, beside its answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    /// Each question's answer, by the question's own id, in the
    /// decision's order.
    pub answers: IndexMap<String, Answer>,
    /// The model that answered, as Jev names the version.
    pub model: Option<String>,
    /// What it counted of the request.
    pub usage: Option<Value>,
}

/// What Jev `answered`, read as the answers to what was `asked`: rule
/// 7.
pub fn said(asked: &Asked, answered: &Value) -> Result<Said, String> {
    let number = |of: &Value| of.is_number().then(|| of.clone());
    let mut answers = IndexMap::with_capacity(asked.questions.len());
    for (place, (id, kind)) in asked.questions.iter().enumerate() {
        let no = |what: &str| format!("Jev's answer to question `{id}` {what}");
        let Some(answer) = answered.pointer(&format!("/answers/{}", key(place))) else { return Err(no("is missing")) };
        let read = match kind {
            Kind::Noul => json!({ "noul": answer.get("noul").and_then(number).ok_or_else(|| no("states no `noul`"))? }),
            Kind::Choice(options) => {
                let mut probabilities = Map::new();
                for option in options {
                    let probability = answer.get("probabilities").and_then(|all| all.get(option)).and_then(number).ok_or_else(|| no(&format!("states no probability for the option `{option}`")))?;
                    probabilities.insert(option.clone(), probability);
                }
                json!({ "probabilities": probabilities })
            }
            Kind::Score(levels) => {
                let probabilities = (0..*levels).map(|level| answer.get("probabilities").and_then(|all| all.get(level.to_string())).and_then(number).ok_or_else(|| no(&format!("states no probability for level {level}")))).collect::<Result<Vec<Value>, String>>()?;
                json!({ "probabilities": probabilities })
            }
        };
        let answer: Answer = serde_json::from_value(read).map_err(|error| no(&format!("does not read: {error}")))?;
        answers.insert(id.clone(), answer);
    }
    Ok(Said { answers, model: answered.get("model").and_then(Value::as_str).map(str::to_owned), usage: answered.get("usage").cloned() })
}

/// Why Jev did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// It said to wait longer than the agent has left: rule 10.
    Wait(Wait),
    /// It was not reached, or its answer was not read.
    Reach(String),
    /// It refused: the status, and what it said.
    Status {
        /// The HTTP status.
        code: u16,
        /// The body, cut to what fits.
        body: String,
    },
}

impl Error {
    /// It, as a notification says it.
    pub fn message(&self) -> Value {
        match self {
            Error::Wait(wait) => wait.said("jev"),
            Error::Reach(why) => json!({ "kind": "jev", "error": why }),
            Error::Status { code, body } => json!({ "kind": "jev", "status": code, "error": told(body) }),
        }
    }
}

/// What a refusal's `body` says: its JSON, or its text.
fn told(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or_else(|_| Value::String(body.to_owned()))
}

/// Jev saying to wait: rule 10.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wait {
    /// The HTTP status: `429`, the account is limited, or `529`, Jev is
    /// overloaded.
    pub code: u16,
    /// What Jev said, cut to what fits.
    pub body: String,
    /// How long until it is asked again.
    pub pause: Duration,
    /// Whether it is the first of the decision's to say the account is
    /// limited.
    pub newly_limited: bool,
}

impl Wait {
    /// It, as a notification says it.
    pub fn message(&self) -> Value {
        self.said("waiting")
    }

    /// It, as a notification of the kind `kind` says it: the pause in
    /// whole seconds, rounded up.
    fn said(&self, kind: &str) -> Value {
        let seconds = self.pause.as_secs() + u64::from(self.pause.subsec_nanos() > 0);
        json!({ "kind": kind, "status": self.code, "error": told(&self.body), "seconds": seconds })
    }
}

/// How long to wait before asking again, after the `tried`th try:
/// what `retry_after` says, in seconds or as a date, however long that
/// is; or, where it says neither, a pause that doubles from one second
/// up to [`LONGEST`]; and [`LEAST`] at least. Rule 10.
fn pause(tried: u32, retry_after: Option<&str>) -> Duration {
    let said = retry_after.map(str::trim).and_then(|said| match said.parse::<f64>() {
        Ok(seconds) => Duration::try_from_secs_f64(seconds).ok(),
        // A date already past is no wait at all.
        Err(_) => httpdate::parse_http_date(said).ok().map(|date| date.duration_since(SystemTime::now()).unwrap_or_default()),
    });
    said.unwrap_or_else(|| Duration::from_secs(1 << tried.min(5)).min(LONGEST)).max(LEAST)
}

/// Put what was `asked` to Jev at `base`, with `api_key`, and answer
/// what it said: rules 7 and 10. `waiting` is told each time Jev
/// says to wait, before the wait.
pub async fn ask(base: &str, api_key: &str, agent: &Agent, asked: &Asked, waiting: impl Fn(Wait)) -> Result<Said, Error> {
    let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(30)).timeout(Duration::from_secs(300)).build().map_err(|error| Error::Reach(error.to_string()))?;
    let mut tried: u32 = 0;
    let mut limited = false;
    let (most, mut waited) = (Duration::from_secs(agent.max_wait_seconds), Duration::ZERO);
    loop {
        let mut request = http.post(format!("{base}{PATH}")).bearer_auth(api_key).json(&asked.body);
        // What TypeSafe has an account opt in to, by a header.
        if asked.images {
            request = request.header("TypeSafe-Danger-Zone-Images", "true");
        }
        if agent.long_context {
            request = request.header("TypeSafe-Danger-Zone-Long-Context", "true");
        }
        let answered = request.send().await.map_err(|error| Error::Reach(format!("Jev was not reached: {error}")))?;
        let code = answered.status().as_u16();
        let retry_after = answered.headers().get("retry-after").and_then(|value| value.to_str().ok()).map(str::to_owned);
        let body = answered.text().await.map_err(|error| Error::Reach(format!("Jev's answer was not read: {error}")))?;
        match code {
            200 => {
                let answered: Value = serde_json::from_str(&body).map_err(|error| Error::Reach(format!("Jev's answer is not JSON: {error}")))?;
                return said(asked, &answered).map_err(Error::Reach);
            }
            // Rule 10.
            429 | 529 => {
                let pause = pause(tried, retry_after.as_deref());
                let newly_limited = code == 429 && !limited;
                limited |= newly_limited;
                let wait = Wait { code, body: body.chars().take(MOST).collect(), pause, newly_limited };
                if waited.saturating_add(pause) > most {
                    return Err(Error::Wait(wait));
                }
                waiting(wait);
                tokio::time::sleep(pause).await;
                waited += pause;
                tried = tried.saturating_add(1);
            }
            code => return Err(Error::Status { code, body: body.chars().take(MOST).collect() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::http::{HeaderMap, StatusCode};
    use diverge_sdk::shared::containers::structured_decisions::ChoiceOption;

    use super::*;

    fn agent(images: bool, long_context: bool) -> Agent {
        Agent { model: "jev-latest".to_owned(), keyring: "a1".repeat(32), max_wait_seconds: 3, long_context, images }
    }

    fn text(text: &str) -> Vec<ContentBlock> {
        vec![ContentBlock::text(text)]
    }

    fn picture(kind: &str) -> ContentBlock {
        serde_json::from_value(json!({ "type": "image", "data": "aGVsbG8=", "mimeType": kind })).expect("an image")
    }

    /// A decision of one question of each kind.
    fn decision() -> Decision {
        Decision {
            key: "k".to_owned(),
            content: text("The ticket says: refund me."),
            questions: vec![
                Question::Noul { id: "refund".to_owned(), instructions: text("Does it ask for a refund?") },
                Question::Choice {
                    id: "team".to_owned(),
                    instructions: text("Which team is it for?"),
                    options: vec![ChoiceOption { value: "billing".to_owned(), description: Some(text("Money.")) }, ChoiceOption { value: "technical".to_owned(), description: None }],
                },
                Question::Score { id: "anger".to_owned(), instructions: text("How angry is it?"), levels: vec![text("calm"), text("annoyed"), text("furious")] },
            ],
        }
    }

    #[test]
    fn a_decision_is_asked_as_jev_takes_one() {
        let asked = asked(&agent(false, false), &decision()).expect("asked");
        // Rules 1 to 6.
        assert_eq!(
            serde_json::to_string(&asked.body).expect("JSON"),
            serde_json::to_string(&json!({
                "model": "jev-latest",
                "state": "The ticket says: refund me.",
                "questions": {
                    "q0": { "type": "noul", "instructions": "Does it ask for a refund?" },
                    "q1": { "type": "choice", "instructions": "Which team is it for?", "criteria": { "billing": "Money.", "technical": null } },
                    "q2": { "type": "score", "instructions": "How angry is it?", "criteria": ["calm", "annoyed", "furious"] }
                }
            }))
            .expect("JSON")
        );
        assert!(!asked.images);
        // Rule 2: several parts are an array, a link is its name and address, and none is the empty string.
        let link: ContentBlock = serde_json::from_value(json!({ "type": "resource_link", "uri": "https://example.com/a", "name": "the page" })).expect("a link");
        let mut several = decision();
        several.content = vec![ContentBlock::text("one"), link, ContentBlock::text("three")];
        assert_eq!(super::asked(&agent(false, false), &several).expect("asked").body["state"], json!(["one", "the page: https://example.com/a", "three"]));
        several.content = Vec::new();
        assert_eq!(super::asked(&agent(false, false), &several).expect("asked").body["state"], json!(""));
    }

    #[test]
    fn an_image_is_an_asset_where_the_agent_opts_in() {
        let mut pictured = decision();
        pictured.content = vec![ContentBlock::text("Look:"), picture("image/png"), picture("image/png")];
        // Rule 8: refused where the arguments do not opt in.
        assert!(asked(&agent(false, false), &pictured).expect_err("no images").contains("the decision's content carries an image, and this agent's arguments do not opt in"));
        let asked = asked(&agent(true, false), &pictured).expect("asked");
        let reference = asked.body["state"][1].as_str().expect("a reference").to_owned();
        assert!(asked.images && reference.starts_with("asset-") && reference.len() == 70);
        // One image twice is one asset, referred to twice.
        assert_eq!(asked.body["state"], json!(["Look:", reference, reference]));
        assert_eq!(asked.body["assets"], json!({ reference: { "type": "image", "format": "png", "data_base64": "aGVsbG8=" } }));
        // In a choice, and of a kind Jev does not take.
        let mut gif = decision();
        gif.questions[1] = Question::Choice { id: "which".to_owned(), instructions: text("Which?"), options: vec![ChoiceOption { value: "a".to_owned(), description: Some(vec![picture("image/gif")]) }, ChoiceOption { value: "b".to_owned(), description: None }] };
        assert!(super::asked(&agent(true, false), &gif).expect_err("a gif").contains("question `which`: its choices carry an image of the type `image/gif`"));
        // Audio is never taken.
        let audio: ContentBlock = serde_json::from_value(json!({ "type": "audio", "data": "aGVsbG8=", "mimeType": "audio/wav" })).expect("audio");
        let mut heard = decision();
        heard.questions[0] = Question::Noul { id: "hear".to_owned(), instructions: vec![audio] };
        assert!(super::asked(&agent(true, false), &heard).expect_err("audio").contains("question `hear`: its instructions carry audio"));
    }

    #[test]
    fn what_jev_would_not_take_is_refused_first() {
        let many = |count: usize| (0..count).map(|place| ChoiceOption { value: place.to_string(), description: None }).collect::<Vec<_>>();
        let mut it = decision();
        // Rule 4.
        it.questions[1] = Question::Choice { id: "team".to_owned(), instructions: text("Which?"), options: many(256) };
        assert!(asked(&agent(false, false), &it).expect_err("too many").contains("question `team`: a choice of Jev's has 2 to 255 options, and this has 256"));
        it.questions[1] = Question::Choice { id: "team".to_owned(), instructions: text("Which?"), options: many(255) };
        assert!(asked(&agent(false, false), &it).is_ok());
        // Rule 5.
        it.questions[2] = Question::Score { id: "anger".to_owned(), instructions: text("How?"), levels: (0..11).map(|level| text(&level.to_string())).collect() };
        assert!(asked(&agent(false, false), &it).expect_err("too many").contains("question `anger`: a score of Jev's has 2 to 10 levels, and this has 11"));
        it.questions.clear();
        assert!(asked(&agent(false, false), &it).expect_err("none").contains("at least one question"));
    }

    /// Jev's answer to [`decision`].
    fn answered() -> Value {
        json!({
            "model": "jev-1.14.0",
            "answers": {
                "q2": { "type": "score", "score": 1.43, "legend": { "0": "calm", "1": "annoyed", "2": "furious" }, "probabilities": { "0": 0.0, "1": 0.57, "2": 0.43 }, "confidence": 0.5 },
                "q0": { "type": "noul", "noul": 0.97 },
                "q1": { "type": "choice", "choice": "billing", "probabilities": { "technical": 0.12, "billing": 0.88 }, "confidence": 0.76 }
            },
            "usage": { "input_tokens": 318, "output_tokens": 34 }
        })
    }

    #[test]
    fn an_answer_is_jevs_probabilities_under_each_questions_own_id() {
        let asked = asked(&agent(false, false), &decision()).expect("asked");
        let said = said(&asked, &answered()).expect("said");
        // Rule 7: the decision's order, the options' order, and nothing but probabilities.
        assert_eq!(serde_json::to_string(&said.answers).expect("JSON"), r#"{"refund":{"noul":0.97},"team":{"probabilities":{"billing":0.88,"technical":0.12}},"anger":{"probabilities":[0.0,0.57,0.43]}}"#);
        assert_eq!((said.model.as_deref(), said.usage), (Some("jev-1.14.0"), Some(json!({ "input_tokens": 318, "output_tokens": 34 }))));
        // An answer that lacks what its question needs is no answer.
        let mut lacking = answered();
        lacking["answers"]["q1"]["probabilities"].as_object_mut().expect("an object").remove("technical");
        assert!(super::said(&asked, &lacking).expect_err("lacking").contains("question `team` states no probability for the option `technical`"));
        lacking = answered();
        lacking["answers"].as_object_mut().expect("an object").remove("q0");
        assert!(super::said(&asked, &lacking).expect_err("lacking").contains("question `refund` is missing"));
    }

    #[test]
    fn a_wait_is_what_jev_says_or_doubles() {
        assert_eq!((pause(0, None), pause(1, None), pause(3, None), pause(9, None)), (Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(8), LONGEST));
        assert_eq!((pause(0, Some("3")), pause(0, Some("1.5")), pause(0, Some("600")), pause(2, Some("soon"))), (Duration::from_secs(3), Duration::from_millis(1500), Duration::from_secs(600), Duration::from_secs(4)));
        // What is no length of time is as if nothing were said.
        assert_eq!((pause(0, Some("-1")), pause(0, Some("inf")), pause(0, Some("1e300"))), (Duration::from_secs(1), Duration::from_secs(1), Duration::from_secs(1)));
        // A date is waited for, and one that is past is not.
        let hour = pause(0, Some(&httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(3600))));
        assert!(hour > Duration::from_secs(3590) && hour <= Duration::from_secs(3600), "{hour:?}");
        assert_eq!(pause(0, Some("Sun, 06 Nov 1994 08:49:37 GMT")), LEAST);
        assert_eq!(pause(0, Some("0")), LEAST);
    }

    /// A Jev that answers each request with the next of `answers`, and
    /// keeps what it was asked with.
    async fn fake(answers: Vec<(u16, Value)>) -> (String, Arc<tokio::sync::Mutex<Vec<(HeaderMap, Value)>>>) {
        let asked = Arc::new(tokio::sync::Mutex::new(Vec::new()));
        let (kept, count, answers) = (Arc::clone(&asked), Arc::new(AtomicUsize::new(0)), Arc::new(answers));
        let app = axum::Router::new().route(
            PATH,
            axum::routing::post(move |headers: HeaderMap, axum::Json(body): axum::Json<Value>| {
                let (kept, count, answers) = (Arc::clone(&kept), Arc::clone(&count), Arc::clone(&answers));
                async move {
                    kept.lock().await.push((headers, body));
                    let (status, body) = answers[count.fetch_add(1, Ordering::SeqCst).min(answers.len() - 1)].clone();
                    (StatusCode::from_u16(status).expect("a status"), [("retry-after", "0")], axum::Json(body))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.expect("a port");
        let base = format!("http://{}", listener.local_addr().expect("an address"));
        tokio::spawn(async move { axum::serve(listener, app).await });
        (base, asked)
    }

    #[tokio::test]
    async fn jev_is_asked_with_the_key_and_what_the_agent_opts_in_to() {
        let (base, kept) = fake(vec![(200, answered())]).await;
        let asked = asked(&agent(false, true), &decision()).expect("asked");
        let said = ask(&base, "the-key", &agent(false, true), &asked, |_| ()).await.expect("said");
        assert_eq!(said.answers.len(), 3);
        let kept = kept.lock().await;
        let (headers, body) = &kept[0];
        assert_eq!((kept.len(), body), (1, &asked.body));
        assert_eq!(headers.get("authorization").and_then(|value| value.to_str().ok()), Some("Bearer the-key"));
        assert_eq!((headers.get("typesafe-danger-zone-long-context").and_then(|value| value.to_str().ok()), headers.get("typesafe-danger-zone-images")), (Some("true"), None));
    }

    #[tokio::test]
    async fn jev_saying_to_wait_is_asked_again_and_a_refusal_is_said() {
        // Rule 10: asked again for as long as Jev says to wait, and the
        // account said to be limited once.
        let mut waits: Vec<(u16, Value)> = (0..3).map(|place| (if place % 2 == 0 { 529 } else { 429 }, json!({ "error": "wait" }))).collect();
        waits.push((200, answered()));
        let (base, kept) = fake(waits).await;
        let (told, mut waits) = tokio::sync::mpsc::unbounded_channel();
        let asked = asked(&agent(false, false), &decision()).expect("asked");
        assert!(ask(&base, "k", &agent(false, false), &asked, |wait| told.send(wait).expect("told")).await.is_ok());
        assert_eq!(kept.lock().await.len(), 4);
        // Each wait is told, and the account said to be limited once.
        let waits: Vec<Wait> = std::iter::from_fn(|| waits.try_recv().ok()).collect();
        assert_eq!(waits.len(), 3);
        assert_eq!(waits.iter().map(|wait| wait.newly_limited).collect::<Vec<_>>(), (0..3).map(|place| place == 1).collect::<Vec<_>>());
        assert_eq!(waits[1].message(), json!({ "kind": "waiting", "status": 429, "error": { "error": "wait" }, "seconds": 1 }));
        assert_eq!(Wait { pause: Duration::from_millis(599_100), ..waits[0].clone() }.message()["seconds"], json!(600));
        // A wait past the most is not begun, and with none allowed none is.
        let (base, kept) = fake(vec![(429, json!({ "error": "wait" }))]).await;
        let none = Agent { max_wait_seconds: 0, ..agent(false, false) };
        let failed = ask(&base, "k", &none, &asked, |_| panic!("no wait")).await.expect_err("no wait");
        assert_eq!((kept.lock().await.len(), failed.message()), (1, json!({ "kind": "jev", "status": 429, "error": { "error": "wait" }, "seconds": 1 })));
        let (base, kept) = fake(vec![(529, json!({ "error": "wait" }))]).await;
        let one = Agent { max_wait_seconds: 1, ..agent(false, false) };
        assert!(matches!(ask(&base, "k", &one, &asked, |_| ()).await, Err(Error::Wait(Wait { code: 529, newly_limited: false, .. }))));
        assert_eq!(kept.lock().await.len(), 2);
        // A refusal is not asked again.
        let (base, kept) = fake(vec![(401, json!({ "error": "no such key" }))]).await;
        let refused = ask(&base, "k", &agent(false, false), &asked, |_| ()).await.expect_err("refused");
        assert_eq!(refused, Error::Status { code: 401, body: r#"{"error":"no such key"}"#.to_owned() });
        assert_eq!(refused.message(), json!({ "kind": "jev", "status": 401, "error": { "error": "no such key" } }));
        assert_eq!(kept.lock().await.len(), 1);
        // A decision with an image says so to TypeSafe.
        let (base, kept) = fake(vec![(200, answered())]).await;
        let mut pictured = decision();
        pictured.content.push(picture("image/jpeg"));
        let asked = super::asked(&agent(true, false), &pictured).expect("asked");
        ask(&base, "k", &agent(true, false), &asked, |_| ()).await.expect("said");
        assert_eq!(kept.lock().await[0].0.get("typesafe-danger-zone-images").and_then(|value| value.to_str().ok()), Some("true"));
    }
}
