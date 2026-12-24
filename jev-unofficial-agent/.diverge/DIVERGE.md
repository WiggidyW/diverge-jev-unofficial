---
{
  "type": "agent",
  "name": "jev-unofficial-agent",
  "description": "An unofficial agent that answers structured decisions with TypeSafe's Jev, with the API key in its keyring.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Agent",
    "description": "A Jev agent: which of TypeSafe's Jev models answers its structured\ndecisions, whether it may manage its keyring, and which of Jev's\nexperimental features it opts in to.",
    "type": "object",
    "properties": {
      "model": {
        "description": "The model, as TypeSafe names it: an alias, `jev-latest` or\n`jev-preview`, or a version, as `jev-1.14.0`. An alias moves\nwhen TypeSafe moves it; a version does not.",
        "type": "string"
      },
      "keyring_manager": {
        "description": "Whether the agent itself may change the API key it signs in\nwith: set it, and list the runs made on it. With `false` it\nsigns in from its keyring and cannot change what is in it.",
        "type": "boolean"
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
      "keyring_manager"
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

### 1. Make the agent

```bash
diverge run agents templates create '{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/jev-unofficial-agent"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"model": "jev-latest", "keyring_manager": false}
}'
# {"created":"<agent template id>"}
diverge run agents create '{"template":"<agent template id>","name":"<name>"}'
```

| argument | what it is |
|---|---|
| `model` | The Jev model, as TypeSafe names it. An alias, `jev-latest` or `jev-preview`, moves when TypeSafe moves it. A version, as `jev-1.14.0`, does not. Required. |
| `keyring_manager` | `true` or `false`: whether the agent itself may change the API key it signs in with. Required. |
| `long_context` | `true` asks Jev for its long context: 262k tokens, where it otherwise takes 64k for a request and 32k for each question. TypeSafe calls it experimental, and slower and less accurate. `false` where left out. |
| `images` | `true` lets a decision carry images. TypeSafe calls images experimental. With `false`, a decision that carries one is refused. `false` where left out. |

Any other argument is refused.

### 2. Put your API key in its keyring

Every agent made from this image signs in from one shared keyring, a
tool of its own image. An agent cannot run until the keyring holds the
key, so make the keyring and set the key before the first decision.

The keyring is filled through an agent that may use its tools: give it
to one, such as a Citizen. A Jev agent may use them only where its
template says `"keyring_manager": true`. Make the keyring, and give it
to that agent:

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:0804d6d84284f6236abc4597a937cc0a5750dbb620fa1ae10c740feb0db0273c",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/jev-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"jev_agent_digest": "sha256:<this image's digest>"}
}'
# {"created":"<keyring template id>"}
diverge run agents edit '{"agent":{"name":"<that agent>"},"patch":[{"op":"add","path":"/tools/<keyring template id>","value":{}}]}'
```

Then have that agent put in the API key: send it the credential and ask
it to call `jev-unofficial-keyring_set_typesafe_api_key` with it.

```bash
diverge run agents message '{"agent":{"name":"<that agent>"},"type":"chat","watch":true,
  "content":[{"type":"text","text":"Call jev-unofficial-keyring_set_typesafe_api_key with typesafe_api_key set to <the credential>."}]}'
```

- **Copy the keyring's template as it is**, with the same digest of
  this image you gave the agent. The agent finds its keyring by that
  template: one that differs is another keyring, which no agent signs
  in from.
- **This is done once.** Every later agent of this image shares the
  same keyring, and needs no step 2.
- **The credential is then in that agent's messages and its log**, and
  in your shell's history.

## Using it

Send it a structured decision:

```bash
diverge run agents message '{"agent":{"name":"<name>"},"type":"structured_decisions","watch":true,
  "content":[{"type":"text","text":"Review this pull request."}],
  "questions":[
    {"id":"verdict","type":"choice","instructions":[{"type":"text","text":"What should happen?"}],
     "options":[{"value":"merge"},{"value":"revise"}]}
  ]}'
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
- **Where Jev says to wait, the agent waits and asks again**, five
  times in all. A run still told to wait then fails.
- **TypeSafe says Jev leans toward a choice's first option**, reads
  instructions literally, and is weak at arithmetic and at comparing
  dates. Write what you ask with that in mind.

## What it is allowed to do

It asks to use the API of the tools it has, which is how it signs in
from its keyring. It asks the civilization for nothing else.

With `keyring_manager: true` the agent can also set the API key, and
list the runs made on it. It is never shown the key.

## What it keeps

Nothing. Each decision is answered from what it carries: the agent has
no conversation, and no memory of the last one.

A new release of this image is a new keyring. Agents made from another
digest of this image do not share this one's key: do step 2 again for
them.

## If it does not run

| what you see | why | what to do |
|---|---|---|
| The run fails with "the keyring holds no TypeSafe API key: set one in it" | No key was set, or it was set in a keyring made from another template | Step 2 again, exactly as written. `diverge run agents get '{"agent":{"name":"<name>"}}'` shows, under `dependencies`, the id of the keyring template you made, when it is right |
| The run fails with what TypeSafe said | The key was refused, or the account is limited. The keyring's list of runs says which | Set a working key, or wait out the limit |
| A chat message is refused | The agent takes structured decisions only | Send a decision |

Source: [github.com/WiggidyW/diverge-jev-unofficial](https://github.com/WiggidyW/diverge-jev-unofficial),
in the folder [`jev-unofficial-agent`](https://github.com/WiggidyW/diverge-jev-unofficial/tree/main/jev-unofficial-agent).
