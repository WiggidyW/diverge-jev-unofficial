---
{
  "type": "agent",
  "name": "jev-unofficial-agent",
  "description": "An unofficial agent that answers structured decisions with TypeSafe's Jev, with the API key in its keyring.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Agent",
    "description": "A Jev agent: which of TypeSafe's Jev models answers its structured\ndecisions, the keyring it signs in from, and which of Jev's\nexperimental features it opts in to.",
    "type": "object",
    "properties": {
      "model": {
        "description": "The model, as TypeSafe names it: an alias, `jev-latest` or\n`jev-preview`, or a version, as `jev-1.14.0`. An alias moves\nwhen TypeSafe moves it; a version does not.",
        "type": "string"
      },
      "keyring": {
        "description": "The keyring the agent signs in from, by its tool template's\nid.",
        "type": "string",
        "minLength": 64,
        "maxLength": 64,
        "pattern": "^[0-9a-f]{64}$"
      },
      "max_wait_seconds": {
        "description": "The most seconds one decision may spend waiting, in all, where\nJev says to wait. A wait that would go past it fails the\ndecision at once; `0` never waits.",
        "type": "integer",
        "format": "uint64",
        "minimum": 0
      },
      "long_context": {
        "description": "Whether to ask Jev for its long context: 262k tokens for a\nrequest and for each question, where it otherwise takes 64k\nfor a request and 32k for each question. TypeSafe calls it\nexperimental, and slower and less accurate. Absent, `false`.",
        "type": "boolean"
      },
      "images": {
        "description": "Whether a decision may carry images: PNG and JPEG, in its\nprompt, its questions' instructions, and its choices. TypeSafe\ncalls images experimental. `false` refuses a decision that\ncarries one. Absent, `false`.",
        "type": "boolean"
      }
    },
    "additionalProperties": false,
    "required": [
      "model",
      "keyring",
      "max_wait_seconds"
    ]
  },
  "memory": 100663296,
  "disk": 268435456,
  "mode": "lazy",
  "chat": false,
  "structured_decisions": {
    "prompt_modalities": {
      "image": true,
      "audio": false,
      "file": false
    },
    "instruction_modalities": {
      "image": true,
      "audio": false,
      "file": false
    },
    "choice_modalities": {
      "image": true,
      "audio": false,
      "file": false
    }
  }
}
---
# Jev agent (unofficial)

An agent whose answers come from **Jev**, TypeSafe AI's model, reached
with **your own API key**. It answers structured decisions, and
nothing else: Jev writes no text, so the agent takes no chat.

This image is not made, endorsed or supported by TypeSafe AI. Its
terms apply to you.

## Before you start

A TypeSafe account and its API key. Every run is counted against that
account.

## Setting it up

### 1. Make its keyring

The agent signs in from a keyring: a tool of
[`jev-unofficial-keyring`](https://diverge.network/registry/ronald/jev-unofficial-keyring).
Make a tool template. This is version 1.0.6 of the keyring, released with
this agent:

```json
{
  "image": {"digest": "sha256:f3d2860e7bc7966dc67498455a6f232c740645aba48d947b38e61c3c6ab54f57",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/jev-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"jev_agent_digest": "sha256:<this image's digest>"},
  "authorizer": "none"
}
```

Attach it to the agent you will keep the API key through, such as a
Citizen: a Jev agent takes no chat, so it cannot be asked to. Then send
that agent the key, and ask it to call
`jev-unofficial-keyring_set_typesafe_api_key` with it.

- **The keyring exists once an agent has it**, and a Jev agent cannot
  run until it holds the key.
- **This is done once.** Any number of Jev agents sign in from one
  keyring.
- **The key is then in that agent's messages and its log.**

### 2. Make the agent

Make an agent template, and an agent from it:

```json
{
  "type": "agent",
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/jev-unofficial-agent"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"model": "jev-latest", "keyring": "<the keyring's template id>", "max_wait_seconds": 600},
  "authorizer": {"template": "<an authorizer tool's template id>"},
  "tools": []
}
```

| argument | what it is |
|---|---|
| `model` | The Jev model, as TypeSafe names it. An alias, `jev-latest` or `jev-preview`, moves when TypeSafe moves it. A version, as `jev-1.14.0`, does not. Required. |
| `keyring` | The keyring it signs in from, by its tool template's id. Required. |
| `max_wait_seconds` | The most seconds one decision may spend waiting, in all, where Jev says to wait. A longer wait fails the decision at once. `0` never waits. Required. |
| `long_context` | `true` asks Jev for its long context: 262k tokens, where it otherwise takes 64k for a request and 32k for each question. TypeSafe calls it experimental, and slower and less accurate. `false` where left out. |
| `images` | `true` lets a decision carry images. TypeSafe calls images experimental. With `false`, a decision that carries one is refused. `false` where left out. |

- **`authorizer`** must let the agent use its keyring: see
  [What it is allowed to do](#what-it-is-allowed-to-do).
- **`tools`** is empty: Jev uses none.

## Using it

Send it a structured decision, such as this one:

```json
{
  "type": "structured_decisions",
  "content": [{"type": "text", "text": "Review this pull request."}],
  "questions": [
    {"id": "verdict", "type": "choice",
     "instructions": [{"type": "text", "text": "What should happen?"}],
     "options": [{"value": "merge"}, {"value": "revise"}]}
  ]
}
```

| a question | is answered with |
|---|---|
| a `noul` | its one probability |
| a `choice` | a probability for each option |
| a `score` | a probability for each level |

- **The answers are Jev's probabilities, and nothing made of them.**
  Jev's own pick, score and confidence are not passed on.
- **Every question is answered by itself.** One question's answer does
  not bear on another's.
- **It takes text, and images where `images` is `true`**: PNG and
  JPEG, in a decision's content, in a question's instructions, and in
  a choice's options and a score's levels. It takes no audio and no
  files.
- **Decisions sent together are asked together.** Each is answered as
  soon as Jev answers it, whatever order that is.
- **Each decision says which model answered**, as a notification
  carrying the decision's `key`: the version TypeSafe resolved the name
  to, and the tokens it counted.

## What to know before you rely on it

- **A choice has 255 options at most, and a score has 2 to 10
  levels.** A decision past either is refused before Jev is asked,
  with which question and why.
- **A decision too long for Jev, or an image it will not take, is
  refused by Jev.** A notification under the decision's `key` carries
  what it said, and the run ends with an error naming the decision.
- **Where Jev says to wait, the agent waits as long as it says and asks
  again**, up to `max_wait_seconds` in all. A notification under the decision's
  `key` carries what Jev said each time, and the `seconds` until it is
  asked again.
- **TypeSafe says Jev leans toward a choice's first option**, reads
  instructions literally, and is weak at arithmetic and at comparing
  dates. Write what you ask with that in mind.

## What it is allowed to do

What its template's `authorizer` allows. It makes one request, and
gives a justification with it:

| request | what for |
|---|---|
| `tools/api`, of the keyring it names | to get the API key at the start of every run, and to report how each decision put to Jev on it ended |

- **An authorizer tool** of yours has to allow `tools/api` on the
  keyring, and no more.
- **`"admin"`** allows it too. Jev cannot make requests of its own, so
  the agent still makes no other.
- **`"none"`** keeps the agent from signing in, so it cannot run.

## What it keeps

Nothing. Each decision is answered from what it carries: the agent has
no conversation, and no memory of the last one.

A new release of this image needs a new keyring. A keyring serves the
agents of one digest of this image: make another for the new digest,
and set the key in it.

## If it does not run

| what you see | why | what to do |
|---|---|---|
| The run fails with "the agent is not authorized to use its keyring" | Its `authorizer` refused, and what it said follows | Have the authorizer allow `tools/api` on the keyring |
| The run fails with "the civilization has no keyring made from the template" | No agent has ever had the keyring `keyring` names | Attach the keyring to an agent, and set the key in it |
| The run fails with "an agent of another image than the one this keyring is for" | The keyring's `jev_agent_digest` is another image's | Make a keyring with this image's digest |
| The run fails with "the keyring holds no TypeSafe API key: set one in it" | No key was set in the keyring the agent names | Set the key in it |
| The run fails with what TypeSafe said | It refused the key or the decision. The keyring's list of runs shows an `authorization_failure` where it was the key | Set a working key, or change the decision |
| The run fails with the `status` 429 or 529, and `seconds` | Jev said to wait that long, more than `max_wait_seconds` leaves | Try again later, or make an agent with a higher `max_wait_seconds` |
| Notifications of the `kind` `waiting`, and no answer yet | Jev says to wait: with the `status` 429 the account is limited, and with 529 Jev is overloaded | Wait, or for 429 raise the account's limit |
| A chat message is refused | The agent takes structured decisions only | Send a decision |

Source: [github.com/WiggidyW/diverge-jev-unofficial](https://github.com/WiggidyW/diverge-jev-unofficial),
in the folder [`jev-unofficial-agent`](https://github.com/WiggidyW/diverge-jev-unofficial/tree/main/jev-unofficial-agent).
