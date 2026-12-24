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
Every agent of one Jev agent image shares one keyring, and each run
signs in from it.

This image is not made, endorsed or supported by TypeSafe AI.

## Setting it up

Make the keyring for your Jev agent image, and give it to the agent you
will keep it through: one that may use its tools (see "Who can use its
tools"), such as a Citizen.

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:<the keyring digest the agent's page names>",
            "references": [{"registry": "registry.diverge.network", "name": "ronald/jev-unofficial-keyring"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"jev_agent_digest": "sha256:<the Jev agent image's digest>"}
}'
# {"created":"<keyring template id>"}
diverge run agents edit '{"agent":{"name":"<that agent>"},"patch":[{"op":"add","path":"/tools/<keyring template id>","value":{}}]}'
```

- **`jev_agent_digest`** is the digest of the Jev agent image your
  agents are made from. It is the keyring's one argument.
- **Copy the template as it is, and add nothing.** The agents find
  their keyring by this template: one that differs is another keyring,
  which no agent signs in from.
- **Once is enough.** Every agent of that image signs in from it,
  whether or not you gave it the keyring yourself.

## Using it

Its tools are used by the agent you gave it to, which sees each as
`jev-unofficial-keyring_<tool>`. To put in the API key, send that agent
the credential in a message and ask it to call
`jev-unofficial-keyring_set_typesafe_api_key` with it:

```bash
diverge run agents message '{"agent":{"name":"<that agent>"},"type":"chat","watch":true,
  "content":[{"type":"text","text":"Call jev-unofficial-keyring_set_typesafe_api_key with typesafe_api_key set to <the credential>."}]}'
```

The credential is then in that agent's messages and its log, and in your
shell's history.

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
| `usage_limited` | TypeSafe limited the account: too many requests, or too many tokens, for its plan |

A failure also has `partial`: `true` if the run had gone some way
before it failed.

## Who can use its tools

- **A Jev agent**, only where its template says
  `"keyring_manager": true`. It sees them as
  `jev-unofficial-keyring_set_typesafe_api_key` and
  `jev-unofficial-keyring_list_typesafe_api_key_runs`. Otherwise it
  signs in from the keyring and cannot change it.
- **Any other agent you give the keyring to**, with the same
  `agents edit` as above. Give it only to an agent you would trust
  with the key's upkeep.

## What it is allowed to do

It asks to read the templates, arguments included, of the agents that
have it. It reads one thing there: a Jev agent's `keyring_manager`.

It has an API, which the Jev agents use by themselves to sign in.
There is nothing in it for you to call.

## What it keeps

The key, and the record of the runs made on it, until the keyring's
template is deleted.

A keyring belongs to one digest of the Jev agent image. Agents made
from another digest, a new release among them, have another keyring,
which starts empty.

Source: [github.com/WiggidyW/diverge-jev-unofficial](https://github.com/WiggidyW/diverge-jev-unofficial),
in the folder [`jev-unofficial-keyring`](https://github.com/WiggidyW/diverge-jev-unofficial/tree/main/jev-unofficial-keyring).
