# diverge-jev-unofficial

An unofficial [Diverge](https://github.com/divergenetwork/Diverge) agent
for [Jev](https://typesafe.ai), TypeSafe AI's model: it answers
structured decisions with Jev's probabilities, with your own API key.

This project is not made, endorsed or supported by TypeSafe AI. You need
your own TypeSafe account and API key, and its terms apply to you.

Two images, each with a page of its own that says how to set it up and
use it:

| image | what it is |
|---|---|
| [`jev-unofficial-agent`](jev-unofficial-agent/.diverge/DIVERGE.md) | The agent. You give it a Jev model. It answers structured decisions with Jev's probabilities, and takes no chat. |
| [`jev-unofficial-keyring`](jev-unofficial-keyring/.diverge/DIVERGE.md) | The agent's keyring: the tool that holds the TypeSafe API key. Every agent of the image shares one. |

What to know first:

- **The API key is no argument.** You set it in the keyring once, and
  every agent of the image signs in from it.
- **Every run is counted against your TypeSafe account.**

## Images

What follows is for building and releasing the images. Using them
takes nothing below this line but the table of digests.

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
  agent. Then put the same digest in the
  keyring template the agent's own `DIVERGE.md` shows.
- **It signs in with no secret:** each registry repository lists this
  GitHub repository as a publisher.
- **The version of Diverge it is built for** is the version of the
  `diverge-sdk` dependency in the root's `[workspace.dependencies]`.
  The registry is told it of the image just published. The dependency
  must name one version, as `"1.0.4"` or `{ version = "1.0.4" }` do.

## License

MIT. See [LICENSE](LICENSE).
