# Snippets

[![Tests][tests-badge]][tests-workflow]
[![Blood][blood-badge]](https://github.com/anomalyco/blood)
[![Nix][nix-badge]](https://nixos.org/)
[![License: MIT][mit-badge]](https://opensource.org/licenses/MIT)

A Language Server Protocol (LSP) implementation for code snippet completion, written in [Blood](https://github.com/anomalyco/blood) and designed to integrate with the Helix editor and other LSP-compatible editors.

[![asciicast](snippets.gif)](https://asciinema.org/a/3n6Jo2vDJN7YHpAt)

## Features

- **LSP-Compliant** - Full support for the Language Server Protocol
- **Simple Configuration** - Plain `key=value` snippet definitions
- **Helix Integration** - Optimized for the Helix editor
- **Debug Logging** - Built-in debugging via `SNIPPETS_DEBUG`

## Development environment

Everything is provided by the Nix flake (x86_64-linux; Blood 0.0.19 provided
by the flake, with a Clang/LLD wrapper as `$BLOOD_CC`):

```bash
nix develop            # shell with the pinned Blood compiler on PATH
blood test             # inner loop while editing
blood check && blood lint   # finish gate
blood build -o snippets snippets.main
```

Or build through Nix directly (runs the test suite in the check phase):

```bash
nix build              # builds ./result/bin/snippets, runs `blood test`
nix flake check
```

> **Caveat:** `nix build` creates a `./result` symlink, and Blood's loader
> refuses symlinks inside a package directory. Either delete it before
> running Blood commands, or build without writing it into the project,
> e.g. `nix build --no-link --print-out-paths`.

Note: Nix flakes only see tracked or staged files — run `git add` on new files once if `nix develop` reports that it cannot find the flake.

### Why the flake rebuilds the std-store

Blood's prebuilt `std-store` is paired with the exact bytes of the `blood`
executable (the compiler hashes `/proc/self/exe` and compares it with the K2
sysroot manifest). Upstream binaries are built for generic glibc
(`/lib64/ld-linux-x86-64.so.2`) and cannot run on NixOS; loading them through
the Nix loader or patching them with patchelf changes their bytes and the
prebuilt std-store is refused (`sysroot manifest does not match this compiler
at byte 0`).

So the flake follows Blood's own remedy: it patches the upstream binaries for
the Nix glibc, then rebuilds the std-store **with the patched compiler** from
the pinned upstream sources:

```sh
blood build --std-store DIR   # run inside the v0.0.19 source checkout
```

Both downloads are hash-pinned in `flake.nix` (release archive hash taken from
the release `SHA256SUMS.txt`). To upgrade Blood, bump `bloodVersion` and
update the two `hash` values. Do not strip the compiler binary: its bytes are
paired with the rebuilt store.

Blood also needs Clang 16+ (`$BLOOD_CC`) for native links. The flake forces
`clang -fuse-ld=lld`: GNU ld rejects Blood's native test binaries (a TLS
alloc-counter definition mismatching std-archive references), while lld links
them cleanly.

## Production install

```bash
nix build .#snippets
install -m 755 result/bin/snippets ~/.local/bin/snippets
cp snippets.toml ~/.config/helix/snippets.toml
```

The resulting binary is a single native executable and runs without the Blood toolchain or any environment variables set.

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
command = "/home/user/.local/bin/snippets"

[[language]]
name = "markdown"
language-servers = ["snippets"]

[[language]]
name = "lean"
language-servers = ["lean", "snippets"]
```

## Layout

All files share the `snippets` namespace; tests are inline `test "..."` blocks beside the code they cover (`blood test`).

- `types.blood` — `Config`, `Snippet`, and the `Error` type
- `toml_parser.blood` — the simple `key=value` snippets parser (not TOML; see the comment in the file)
- `config.blood` — config/snippet loading and `SNIPPETS_DEBUG`
- `json_rpc.blood` — JSON-RPC message type, `Content-Length` framing over a buffered stdin `Reader`; JSON itself is `std.json.Value`
- `protocol.blood` — server state, completion, message dispatch
- `main.blood` — the stdin/stdout server loop
- `package.blood` — Blood package manifest (entry `snippets.main`)
- `flake.nix` — pinned Blood toolchain (std-store rebuilt from source) and package builds

## License

MIT License

[tests-badge]: https://github.com/lamg/snippets/actions/workflows/test.yml/badge.svg
[tests-workflow]: https://github.com/lamg/snippets/actions/workflows/test.yml
[blood-badge]: https://img.shields.io/badge/Blood-0.0.19-blue?style=flat-square
[nix-badge]: https://img.shields.io/badge/Nix-flake-5277C3?style=flat-square&logo=nixos&logoColor=white
[mit-badge]: https://img.shields.io/badge/License-MIT-yellow?style=flat-square
