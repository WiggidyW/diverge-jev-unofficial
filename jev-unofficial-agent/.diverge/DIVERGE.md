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
        "description": "Whether the agent may manage the credential in its keyring: set\nthe API key, and list the runs made on it. The agent has the\nkeyring either way. `false` leaves it no tool of the keyring's\nto call. Required: neither is the default.",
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

This image is not made, endorsed or supported by TypeSafe AI. You need
your own TypeSafe account and API key, and its terms apply to you.

Source: [github.com/WiggidyW/diverge-jev-unofficial](https://github.com/WiggidyW/diverge-jev-unofficial),
in the folder [`jev-unofficial-agent`](https://github.com/WiggidyW/diverge-jev-unofficial/tree/main/jev-unofficial-agent).

Image: [`registry.diverge.network/ronald/jev-unofficial-agent`](https://diverge.network/registry/ronald/jev-unofficial-agent).

## What you need

A TypeSafe API key, put in the agent's keyring.

## Arguments

A minimal template's arguments:

```json
{
  "model": "jev-latest",
  "keyring_manager": false
}
```

- **`model`**, required: the Jev model, as TypeSafe names it. An
  alias, `jev-latest` or `jev-preview`, moves when TypeSafe moves it.
  A version, as `jev-1.14.0`, does not.
- **`keyring_manager`**, required, `true` or `false`: whether the
  agent itself may change the credential in its keyring. See "The
  keyring" below.
- **`long_context`**, `true` or `false`, `false` where absent: asks
  Jev for its long context, 262k tokens where it otherwise takes 64k
  for a request and 32k for each question. TypeSafe calls it
  experimental, and slower and less accurate.
- **`images`**, `true` or `false`, `false` where absent: lets a
  decision carry images. TypeSafe calls images experimental. With
  `false`, a decision that carries one is refused.

No credential is an argument. Nothing else is taken.

## The keyring

Every agent made from this image comes with a keyring: a tool that
holds one TypeSafe API key. All of them share it, and sign in from
it. Its tools set the key and list the runs made on it. Neither shows
the key.

**Set the key in the keyring before the first run.** An agent whose
keyring holds none cannot run. Whatever has the keyring's tools can
set it: an agent with `keyring_manager: true`, or anything else that
declares the keyring, as its own document says how.

`keyring_manager` decides whether the agent itself gets those tools.
With `false` it signs in from the keyring and cannot change what is in
it. With `true` it can.

## Using it

- **It answers structured decisions.** It takes no chat message.
- **A decision is put to Jev whole**: its content as Jev's state, and
  each question as a question of Jev's.

  | a question | is Jev's | and is answered with |
  |---|---|---|
  | a noul | `noul` | its one probability |
  | a choice | `choice`, its options as the criteria | a probability for each option |
  | a score | `score`, its levels as the criteria | a probability for each level |

- **The answers are Jev's probabilities, and nothing made of them.**
  What Jev makes of them itself, its pick, its score and its
  confidence, is not passed on.
- **It takes text, and images where `images` is `true`**: PNG and
  JPEG, in a decision's content, in a question's instructions, and in
  a choice's options and a score's levels. It takes no audio and no
  files.
- **It keeps nothing.** Each decision is answered from what it
  carries: the agent has no conversation, and no memory of the last
  one.
- **A run says which model answered**, as a notification: the version
  TypeSafe resolved the name to, and the tokens it counted.

## What to know before you rely on it

- **Jev has limits a decision may pass.** A choice has 255 options at
  most, and a score has 2 to 10 levels. A decision past either is
  refused before Jev is asked, with which question and why.
- **Jev's own limits on size and on images are Jev's to enforce.** A
  decision too long for its context, or an image it will not take, is
  refused by Jev, and the run's fatal notification carries what it
  said.
- **Where Jev says to wait, the agent waits and asks again**, five
  times in all. A run that is still told to wait fails.
- **A run fails if the key is refused, or the account is limited.**
  The run's fatal notification carries what TypeSafe said, and the
  keyring's run history records which of the two it was.
- **Every question is answered by itself.** Jev does not let one
  question's answer bear on another's.
- **TypeSafe says Jev leans toward a choice's first option**, reads
  instructions literally, and is weak at arithmetic and at comparing
  dates. What it is asked is best written with that in mind.
