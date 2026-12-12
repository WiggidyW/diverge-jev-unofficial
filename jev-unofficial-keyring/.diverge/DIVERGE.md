---
{
  "type": "tool",
  "name": "jev-unofficial-keyring",
  "description": "Holds the TypeSafe API key that Jev agents sign in with, and the tools that keep it.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments the tool is made with.\n\nThe tool holds the credential the Jev agent signs in with:\none TypeSafe API key. It is a dependency\ntool, one for every agent that declares it with the same\narguments, and it serves its tools to whoever declares it; except\nthat an agent of the Jev agent's own image is served them only\nwhere its template says it may be. See [`caller`](crate::caller).\n\nA Jev agent declares the tool itself, and gives its own image's\ndigest, which it is told at its registration.",
    "type": "object",
    "properties": {
      "jev_agent_digest": {
        "description": "The image of the Jev agent: its manifest digest,\n`<algorithm>:<hex>`. An agent of this image is served the\ntool's tools only where its template's `keyring_manager` is\n`true`. Every other caller is served them.",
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

The tool that holds what the **Jev agent** signs in with: one
TypeSafe API key. Every Jev agent comes with it, they all
share one, and each run signs in from it.

This image is not made, endorsed or supported by TypeSafe AI.

Source: [github.com/WiggidyW/diverge-jev-unofficial](https://github.com/WiggidyW/diverge-jev-unofficial),
in the folder [`jev-unofficial-keyring`](https://github.com/WiggidyW/diverge-jev-unofficial/tree/main/jev-unofficial-keyring).

Image: [`registry.diverge.network/ronald/jev-unofficial-keyring`](https://diverge.network/registry/ronald/jev-unofficial-keyring).

## Its tools

| tool | what it does |
|---|---|
| `set_typesafe_api_key` | Sets the TypeSafe API key, in place of any set before. Takes `typesafe_api_key`. The runs of the key it replaces are deleted for good. |
| `list_typesafe_api_key_runs` | Lists the runs made on the API key. Takes a `limit`, and optionally `before_index`. |

**No tool shows the key.** It is never returned.

## Runs

Runs are listed newest first, at most `limit` (1 to 1000). To read
further back, give the `index` of the oldest run you have as
`before_index`. A run looks like this:

```json
{ "index": 812, "at": "2026-12-03T23:10:00Z", "status": "usage_limited", "partial": true }
```

| `status` | what happened |
|---|---|
| `success` | the run worked |
| `authorization_failure` | the key was refused |
| `usage_limited` | TypeSafe limited the account: too many requests, or too many tokens, for its plan |

A failure also has `partial`: `true` if the run had gone some way
before it failed, `false` if it failed up front.

## Who gets the tools

- **A Jev agent** gets them only if its template has
  `keyring_manager: true`. Otherwise it has the keyring and none of
  its tools.
- **Anything else that declares the keyring** gets them.

## Giving another agent the keyring

A Jev agent declares the keyring by itself. To let another
agent set the same key, declare the keyring in that agent's template
with the same argument: the Jev agent image's digest.

```json
{
  "image": {
    "digest": "the digest of this keyring image",
    "references": [{ "registry": "registry.diverge.network", "name": "ronald/jev-unofficial-keyring" }]
  },
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": { "jev_agent_digest": "the digest of the Jev agent image" }
}
```

The keyring is one for everything that declares it with the same
argument. A different `jev_agent_digest` is a different
keyring, with a key of its own.
