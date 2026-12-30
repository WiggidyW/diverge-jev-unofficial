---
{
  "type": "tool",
  "name": "jev-unofficial-keyring",
  "description": "Holds the TypeSafe API key that Jev agents sign in with, and the tools that keep it.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "Which Jev agents the keyring is for.",
    "type": "object",
    "properties": {
      "jev_agent_digest": {
        "description": "The digest of the Jev agent image whose agents sign in from\nthis keyring, as `sha256:…`. A different digest is a different\nkeyring, with a key of its own.",
        "type": "string"
      }
    },
    "additionalProperties": false,
    "required": [
      "jev_agent_digest"
    ]
  },
  "memory": 100663296,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "template",
  "api": true
}
---
# Jev keyring (unofficial)

Holds what the **Jev agents** sign in with: one TypeSafe API key.
Any number of agents share one keyring, and each run signs in from it.

This image is not made, endorsed or supported by TypeSafe AI.

## Setting it up

Make a tool template, and attach it to the agent you will keep the API
key through, such as a Citizen:

```json
{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/jev-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"jev_agent_digest": "sha256:<the Jev agent image's digest>"},
  "authorizer": "none"
}
```

- **`jev_agent_digest`** is the digest of the Jev agent image your
  agents are made from. It is the keyring's one argument.
- **`authorizer`** is `"none"`: the keyring asks the civilization for
  nothing.
- **Each Jev agent names this template's id**, as its `keyring`
  argument. It does not need the keyring as a tool.
- **Another template is another keyring**, which starts empty, whatever
  differs in it.

## Using it

An agent that has it sees each tool as `jev-unofficial-keyring_<tool>`.
To put in the API key, send that agent the key in a message and ask it
to call `jev-unofficial-keyring_set_typesafe_api_key` with it. The key
is then in that agent's messages and its log.

| tool | what it does |
|---|---|
| `set_typesafe_api_key` | Sets the API key, in place of any set before. Takes `typesafe_api_key`. The record of runs made on the key it replaces is deleted. |
| `list_typesafe_api_key_runs` | Lists the runs made on the key. Takes a `limit`, and optionally `before_index`. |

**No tool shows the key.** It is never returned.

A listed run, newest first, at most `limit` of them (1 to 1000). To
read further back, give the `index` of the oldest you have as
`before_index`:

```json
{"index": 812, "at": "2026-12-03T23:10:00Z", "status": "usage_limited", "partial": true}
```

| `status` | what happened |
|---|---|
| `success` | the run worked |
| `authorization_failure` | the key was refused: set a working one |
| `usage_limited` | TypeSafe limited the account: too many requests, or too many tokens, for its plan. The decision waits, where its agent allows it, and is listed again if it is answered |

A failure also has `partial`: `true` if the run had gone some way
before it failed.

## Who can use it

- **Its tools: every agent that has it**, by attachment or by its
  template. Give it only to agents you would trust with the key's
  upkeep.
- **The key itself: agents of the Jev agent image you named**, and
  nobody else. They fetch it to sign in, by its API. There is nothing in
  it for you to call. Any agent made from that image can, once its
  `authorizer` allows it.

## What it keeps

The key, and the record of the runs made on it, until the keyring's
template is deleted.

A keyring belongs to one digest of the Jev agent image. Agents made
from another digest, a new release among them, need another keyring.

Source: [github.com/WiggidyW/diverge-jev-unofficial](https://github.com/WiggidyW/diverge-jev-unofficial),
in the folder [`jev-unofficial-keyring`](https://github.com/WiggidyW/diverge-jev-unofficial/tree/main/jev-unofficial-keyring).
