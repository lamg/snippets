# Snippets

[![Tests][tests-badge]][tests-workflow]
[![Rattle][rattle-badge]](https://github.com/anthropics/rattle)
[![Nix][nix-badge]](https://nixos.org/)
[![License: MIT][mit-badge]](https://opensource.org/licenses/MIT)

A Language Server Protocol (LSP) implementation for code snippet completion, written in [Rattle](https://github.com/anthropics/rattle) (Rust dialect) and designed to integrate with the Helix editor and other LSP-compatible editors.

[![asciicast](snippets.gif)](https://asciinema.org/a/3n6Jo2vDJN7YHpAt)

## Features

- **LSP-Compliant** - Full support for the Language Server Protocol
- **Simple Configuration** - Plain `key=value` snippet definitions
- **Helix Integration** - Optimized for the Helix editor
- **Debug Logging** - Built-in debugging via `SNIPPETS_DEBUG`

## Development environment

Everything is provided by the Nix flake (x86-64 Linux only — that is the only target Rattle supports):

```bash
nix develop            # shell with the pinned Rattle compiler on PATH
./scripts/build.sh     # builds build/snippets and build/snippets-tests
./build/snippets-tests
```

Or build and test through Nix directly:

```bash
nix build .#snippets .#snippets-tests
nix flake check        # rebuilds the test binary and runs the tests
```

Note: Nix flakes only see tracked or staged files — run `git add` on new files once if `nix develop` reports that it cannot find the flake.

### Where the compiler comes from

Upstream Rattle ships source only; bootstrapping the compiler takes 4–6 hours and 32 GiB of RAM. The flake therefore pins an unofficial prebuilt archive (built from `anthropics/rattle@3237c1496`) by SHA-256 — see the comment in `flake.nix`. The compiler binary in that archive hashes to `f33002fb…47e0`, the same hash reported by other independent prebuilt distributions and by an independent from-source bootstrap. To build the compiler yourself instead, follow upstream's `rattle/README.md` (`./bootstrap.sh`) on a machine with enough RAM, then point `RATTLE_BIN`/`RATTLE_LIB` at your build (the library interface files still come from the pinned archive, or rebuild them with Bazel per upstream's "Building without proofs" section).

> [!WARNING]
> Rattle is an unaudited research preview, and this port is built without proofs (`rattle build --unproved` via `scripts/build.sh`): upstream gives no guarantees for such builds. Use it accordingly.

## Production install

```bash
nix build .#snippets-prod   # optimized (-O3) production build
install -m 755 result/bin/snippets ~/.local/bin/snippets
cp snippets.toml ~/.config/helix/snippets.toml
```

The resulting binary is statically linked (~340 KB) and runs without the Rattle toolchain or any environment variables set.

## Running

```bash
snippets
```

The server reads snippets from `~/.config/helix/snippets.toml` (falling back to `./snippets.toml`) and speaks LSP over stdin/stdout. Set `SNIPPETS_DEBUG=1` for debug logging on stderr.

Example snippets file:

```toml
:eq=≡
:neq=≢
:and=∧
:or=∨
:implies=⇒
:follows=⇐
```

The completions are triggered by the characters `:`, `^`, `_`, and `\`. Typing `\` also offers the `:`-prefixed snippets under backslash names (e.g. `\forall` for `:forall`). The full example file in this repository is [snippets.toml](snippets.toml).

Example Helix configuration (`~/.config/helix/languages.toml`):

```toml
[language-server.snippets]
command = "/home/lamg/.local/bin/snippets"

[[language]]
name = "markdown"
language-servers = ["snippets"]

[[language]]
name = "lean"
language-servers = ["lean", "snippets"]
```

## Layout

- `src/types.rs` — `Config` and `Snippet`
- `src/toml_parser.rs` — the simple `key=value` snippets parser
- `src/config.rs` — config/snippet loading and `SNIPPETS_DEBUG`
- `src/json.rs` — a small JSON parser/serializer (Rattle's stdlib has none)
- `src/json_rpc.rs` — JSON-RPC message type and `Content-Length` framing
- `src/protocol.rs` — server state, completion, message dispatch
- `src/main.rs` — the stdin/stdout server loop
- `src/tests_main.rs` — parser, protocol, and framing tests
- `scripts/build.sh` — build both binaries with the Rattle compiler
- `flake.nix` — pinned compiler and reproducible package builds

## License

MIT License

[tests-badge]: https://github.com/lamg/snippets/actions/workflows/test.yml/badge.svg
[tests-workflow]: https://github.com/lamg/snippets/actions/workflows/test.yml
[rattle-badge]: https://img.shields.io/badge/Rattle-Rust%20dialect-blue?style=flat-square
[nix-badge]: https://img.shields.io/badge/Nix-flake-5277C3?style=flat-square&logo=nixos&logoColor=white
[mit-badge]: https://img.shields.io/badge/License-MIT-yellow?style=flat-square
