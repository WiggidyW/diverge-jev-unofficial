# diverge-jev-unofficial

An unofficial [Diverge](https://github.com/divergenetwork/Diverge) agent
for [Jev](https://typesafe.ai), TypeSafe AI's model: it answers
structured decisions with Jev's probabilities, with your own API key.

This project is not made, endorsed or supported by TypeSafe AI. You need
your own TypeSafe account and API key, and its terms apply to you.

## Making one

The agent's template arguments:

```json
{
  "model": "jev-latest",
  "keyring_manager": false
}
```

| argument | what it is |
|---|---|
| `model` | The Jev model, as TypeSafe names it: an alias, `jev-latest` or `jev-preview`, or a version, as `jev-1.14.0`. Required. |
| `keyring_manager` | Whether the agent itself may change the credential in its keyring. Required. |
| `long_context` | Whether to ask Jev for its long context, which TypeSafe calls experimental. Optional, `false` where absent. |
| `images` | Whether a decision may carry images, which TypeSafe calls experimental. Optional, `false` where absent. |

No credential is an argument. The TypeSafe API key is in the agent's
keyring: see "The keyring".

## How it works

- **Structured decisions only.** Jev writes no text, so the agent
  takes no chat. Its image's document says so, and the daemon refuses
  a chat message before it reaches the agent.
- **A decision is put to Jev whole.** Its content is Jev's `state`,
  and each question is a question of Jev's: a noul is a `noul`, a
  choice is a `choice` with its options as the criteria, and a score
  is a `score` with its levels as the criteria.
- **The answers are Jev's probabilities, and nothing made of them.**
  A noul's one number, a choice's by option, a score's by level.
- **It keeps nothing.** A decision is answered from what it carries,
  so the agent has no conversation and no database.
- **Text, and images where `images` is `true`.** PNG and JPEG, in a
  decision's content, its questions' instructions, and its choices.
  No audio, and no files.
- **What Jev would not take is refused before it is asked:** a choice
  of more than 255 options, a score of more than 10 levels.
- **Where Jev says to wait, it waits and asks again,** five times in
  all.

## The two images

- **`jev-unofficial-agent`** is the agent: it puts a decision to Jev,
  and answers with what Jev said. It declares the keyring as its
  dependency by itself.
- **`jev-unofficial-keyring`** is the agent's keyring: a dependency
  tool that holds one TypeSafe API key, in its compartment of the
  scope `template`.

### The keyring

- **One for every agent of the agent's image.** The keyring is of
  scope `template`, and the agent declares it with one argument, the
  digest of the agent's own image. Every agent of that image declares
  the same keyring, whatever its own template.
- **Two tools:** `set_typesafe_api_key`, and
  `list_typesafe_api_key_runs`, newest first, by `limit` and an
  optional `before_index`. Neither returns the key.
- **A run has an index, a time, and a status:** `success`,
  `authorization_failure` or `usage_limited`, a failure also saying
  whether it was `partial` or up front. A key's runs go with it for
  good: setting the API key deletes the runs of the key it replaces.
- **Who is served the tools.** Every request carries the caller the
  daemon attested. An agent whose image is the Jev agent's is served
  them only where its template's `keyring_manager` is `true`, which
  the keyring reads from the daemon. Every other caller is served
  them.
- **Its API is how the agent signs in.** Two requests beneath `/api`,
  which the agent makes through the daemon, and which only an agent
  of the keyring's image is answered. `keyring_manager` plays no part
  in them.

  | request | body | answer |
  |---|---|---|
  | `POST /api/credentials` | `{"model"}` | `{"credentials": [{"kind", "id", "credential"}]}`: the key, or none |
  | `POST /api/reports` | `{"kind", "id", "model", "status", "partial"}` | `204`; `404` where the key is gone |

- **What each side declares.** The keyring's image document states
  `"api": true`. The agent asks the daemon for `api` over the
  dependency tools attached to it. The keyring asks for `get` and
  `arguments` over the templates of the agents attached to it, to read
  `keyring_manager`.

### How a run signs in, and reports

- **A run asks the keyring for the key at its start.** With none set,
  the run is refused, saying so.
- **When the run is over, it tells the keyring what became of it,**
  once, as the last thing it does: `success`, or, where TypeSafe
  refused the key (`401`) or still limited the account after it was
  waited on (`429`), that. A failure for any other reason is not the
  key's, and is not told. Whether the report got through changes
  nothing.

## Images

| image | where | version | digest |
|---|---|---|---|
| the keyring | [`registry.diverge.network/ronald/jev-unofficial-keyring`](https://diverge.network/registry/ronald/jev-unofficial-keyring) | 1.0.0 | `sha256:30655c42506b4588397fa4e2d4133f168c3abbefd6b03718d6fc77262c27650b` |
| the agent | [`registry.diverge.network/ronald/jev-unofficial-agent`](https://diverge.network/registry/ronald/jev-unofficial-agent) | 1.0.0 | `sha256:af55b05d319cd2cdc66dd132dd1d3d6cca53536158df6f35e251cf715cb5d1e8` |

Each image is built for `linux/amd64` and `linux/arm64`. Each image's
document states its arguments in full, with their schema:

- [The agent's](jev-unofficial-agent/.diverge/DIVERGE.md)
- [The keyring's](jev-unofficial-keyring/.diverge/DIVERGE.md)

## Building

The repository is one workspace, and each image is built from its
root. The crates take the Diverge SDK from crates.io, so a build needs
the network and nothing beside the repository:

```sh
podman build -f jev-unofficial-keyring/Containerfile .
podman build -f jev-unofficial-agent/Containerfile .
```

## Releasing

Each image has a workflow, run by hand: on GitHub, **Actions**, then
**release keyring** or **release agent**, then **Run workflow**.

- **The version** is the `version` in the image's own `Cargo.toml`.
- **The keyring first, then the agent.** The agent names its keyring
  by digest: release the keyring, read its digest from the run's
  summary, set `KEYRING_DIGEST` in
  `jev-unofficial-agent/src/keyring.rs`, commit, and release the
  agent. Until that is set, the agent declares an image no registry
  holds.
- **It signs in with no secret:** each registry repository lists this
  GitHub repository as a publisher.
- **The version of Diverge it is built for** is the version of the
  `diverge-sdk` dependency in the root's `[workspace.dependencies]`.
  The registry is told it of the image just published. The dependency
  must name one version, as `"1.0.2"` or `{ version = "1.0.2" }` do.

## License

MIT. See [LICENSE](LICENSE).
