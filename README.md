# serde_yaml for neoc

[![Live CI status](https://github.com/flying-dice/neoc-vnd-serde-yaml/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/flying-dice/neoc-vnd-serde-yaml/actions/workflows/ci.yml)

<a href="https://github.com/flying-dice/neoc-vnd-serde-yaml/actions/workflows/ci.yml">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/flying-dice/neoc-vnd-serde-yaml/metrics/dashboard.dark.svg">
    <img alt="Module health dashboard: feature coverage, unit coverage and benchmark timings from CI" src="https://raw.githubusercontent.com/flying-dice/neoc-vnd-serde-yaml/metrics/dashboard.light.svg" width="420">
  </picture>
</a>

The dashboard image is read from this repository's dedicated `metrics` branch. That branch is written by the shared
NeoC metrics publisher (upstream NeoC PR #127), which is not released yet, so the image is pending and may not load
until it is integrated; this README carries no metrics of its own. The CI badge above is live. Feature coverage
measures Rust source lines executed through the Gherkin `.feature` files against the instrumented module, unit
coverage measures the same lines through the Rust unit tests, and the benchmark times this module's decoding against
the reference in [`bench/kit.toml`](bench/kit.toml).

YAML text in and out for [neoc](https://github.com/flying-dice/neoc), as a native module over the
[`serde_yaml`](https://github.com/dtolnay/serde-yaml) crate. It is the `vnd:serde_yaml` module of earlier neoc releases,
with the same four functions and the same typed errors. It ships as a shared library (`neoc-serde_yaml.so`, `.dylib` on
macOS) that neoc loads with `require("@serde_yaml")` once the script is granted `serde_yaml`; nothing is linked into
neoc. This standalone module is optional: neoc keeps YAML among its bundled batteries, and this repository is for a
script that wants the `serde_yaml` crate's reading and writing as a library of its own. The old linked-crate source is
recoverable from this repository's history (see [Recovered from history](#recovered-from-history)); the `_legacy/`
folder is gone from the current tree.

```luau
local serde_yaml = require("@serde_yaml")   -- an alias for the library, see "Get the library"
local doc = assert(serde_yaml.decode_string("name: ada\ntags: [a, b]\nnone: null\n")) :: any
assert(doc.tags[2] == "b" and doc.none == serde_yaml.null)
print(serde_yaml.encode({ name = "ada", tags = { "a", "b" } }))   -- name: ada\ntags:\n- a\n- b
```

## The API

| Function                   | Rust equivalent                               |
|----------------------------|-----------------------------------------------|
| `decode(reader)`           | `serde_yaml::from_slice` on all of the reader |
| `decode_string(text)`      | `serde_yaml::from_slice`                      |
| `encode(value)`            | `serde_yaml::to_string`                       |
| `encode_to(value, writer)` | `serde_yaml::to_string`, written out          |

Plus the constant `serde_yaml.null`. The declarations are in [`types/serde_yaml.d.luau`](types/serde_yaml.d.luau).

- A document is read as plain data, as the linked module read it (through a `serde_json` tree): a mapping is a table
  with string keys (a number or boolean key is its text: `1: one` is `doc["1"]`), a sequence a table of its items
  (marked, so an empty one is written as `[]` again), an alias is a copy of what its anchor holds, a timestamp is its
  text, a block scalar keeps its lines, `0x10` is 16, and `.nan` and `.inf` are null. A whole number past 2^53 is the
  nearest number.
- A tagged value (`!Tag x`), a key that is a sequence or a mapping, an alias with no anchor, and a text with several
  documents are refused. Mappings are written with their keys sorted. A number that is not finite is written `null`.
- A YAML null (and an empty text, or one of only comments) is `serde_yaml.null`; `nil` and `serde_yaml.null` are both
  written `null`. A null member keeps its key.
- A failure is a typed error returned as `nil, err`, whose `kind` is stable: `DecodeError` is `syntax` (with `line` and
  `column`, from 1, and `reason`) or `invalid` (with `reason`: several documents, or nesting past 127 levels),
  `EncodeError` is `unsupported` (with `reason`: a function, thread, buffer, vector or userdata, a sparse array, a key
  that is not a string or number, text that is not UTF-8, nesting past 127 levels, a table that contains itself).
  `decode` adds `io` (`reason`) to the decode kinds, and `encode_to` adds it to the encode kinds. Every error also has
  `message` and `op`.
- A document nests at most 127 levels in both directions (neoc's own limit); the parser stops earlier, at its own
  recursion limit, with a `syntax` error. A table that contains itself, or one nested a hundred thousand deep, is
  refused, never overflowed.
- A wrong argument (`decode_string(42)`, a `decode` argument without `read_all`) is raised, naming the argument.
- `decode(reader)` takes a `std:io` `Reader` as `@neoc/io` hands it to a script and calls `reader:read_all()`, so only
  what is left of the reader is read; any value with that method does as well (a table of Luau functions, for a custom
  source). `encode_to(value, writer)` calls `writer:write(data)` once, with the YAML text, on a `std:io` `Writer` or any
  value with that method. The writer succeeded only when `write` returned `true`: `nil` or `false` with an error is an
  `io` error whose `reason` is the error's `message` (or the text it returned), and so is a `write` that returns nothing
  or raises. Nothing is written when the value cannot be encoded.

### What differs from the linked `vnd:serde_yaml`

A native module is not the linked crate, and the differences are the ones the native ABI forces, plus the explicit
null. Callers change `require("vnd:serde_yaml")` to `require("@serde_yaml")` through a `.luaurc` alias, and grant
`serde_yaml` (and `@neoc/io` for streams).

| linked `vnd:serde_yaml` | this module |
|---|---|
| a YAML `null` read as `nil`, so a null member was a missing key | `serde_yaml.null` everywhere, so a null member keeps its key and writes back; an empty text is `serde_yaml.null` |
| a value that is not plain data (a function, a buffer, a table that contains itself) was **raised** as a wrong argument | returned as `nil, err` with `kind = "unsupported"` |
| `decode` and `encode_to` took only `std:io`'s `Reader` and `Writer`, refusing anything else, and failed with `ReadError` / `WriteError` | the same two userdata, and any value with `read_all` or `write`; the same `ReadError` / `WriteError` kinds |
| nesting past the parser's limit | a `syntax` error as before; a document within it but past 127 levels is `invalid` |
| module name `vnd:serde_yaml` | library name `serde_yaml`, required as `@serde_yaml` through an alias |

A native module cannot yield, so `decode` and `encode_to` call the reader's and writer's methods to completion before
they return. Nothing else about the four functions waits.

A native module has the process's full power, so it is granted by its library name (`--allow serde_yaml`, or
`{ "allow": ["serde_yaml"] }` in `neoc.json`) and a script that holds the grant can do anything the process can. Give
it to the apps that need YAML and no others, and trust where the file came from (the `.sha256` checks the archive
against its download, not its publisher).

## Get the library

Each release has one archive per machine, with a `.sha256` next to it. Download it once per machine, into a `native/`
folder in your project:

| machine | `t` | `e` |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | `so` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `so` |
| macOS arm64 | `aarch64-apple-darwin` | `dylib` |
| macOS x86-64 | `x86_64-apple-darwin` | `dylib` |

**Not yet released.** `gh release list` showed no releases before this port, so there are no older assets to keep; the
first one is `v0.1.0`, cut by tagging `v0.1.0` (Cargo.toml's version) on `main`. Until it exists the commands below have
nothing to download; build from source (see [Develop](#develop)). Once released:

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
a=neoc-serde_yaml-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-serde-yaml/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-serde_yaml.$e" "types/serde_yaml.d.luau" &&
  mv "native/neoc-serde_yaml.$e" "native/serde_yaml.$e" && rm "$a" "$a.sha256"
```

Nothing is unpacked unless both downloads succeed and `shasum` prints `OK`. Alias the library in your project's
`.luaurc` (`{ "aliases": { "serde_yaml": "./native/serde_yaml" } }`), require it as `require("@serde_yaml")`, and grant
it by its library name, in the project's `neoc.json` (`{ "allow": ["serde_yaml"] }`) or on the command line:
`neoc run --allow serde_yaml main.luau`. To read from or write to a `std:io` stream the script also needs `@neoc/io`
(`--allow serde_yaml,@neoc/io`). Don't commit `native/`. Native modules aren't supported on Windows.
[NeoC's native-modules guide for v0.3.0](https://github.com/flying-dice/neoc/blob/v0.3.0/_docs/native-modules/neoc.md)
has the rest.

The archive's declarations, now at `native/types/serde_yaml.d.luau`, declare `require("serde_yaml")` only, so luau-lsp
rejects `require("@serde_yaml")` with them as they are. Leave that file as it is and give luau-lsp a copy that also
accepts the alias, in place of it:

```sh
awk '{ print } $0 == "declare require: ((path: \"serde_yaml\") -> serde_yaml)" { printf "\t& ((path: \"@serde_yaml\") -> serde_yaml)\n" }' \
  native/types/serde_yaml.d.luau > serde_yaml.alias.d.luau
```

## Migrate from `vnd:serde_yaml`

1. Install the library as above and add the alias to `.luaurc`; grant `serde_yaml` (and `@neoc/io` if you pass a
   reader or writer).
2. Replace `require("vnd:serde_yaml")` with `require("@serde_yaml")`. The function names are the same.
3. Where you tested a decoded value against `nil` for a YAML null, compare with `serde_yaml.null`. Where you relied on
   a raised error for a value that is not plain data, read the returned `nil, err` (`kind = "unsupported"`).
4. A `std:io` `Reader` or `Writer` is passed as before; `encode_to` now needs the writer's `write` to return `true`.

## Release

A release is NeoC's reusable [`native-module-release.yml@v0.3.0`](.github/workflows/release.yml): for Linux x86-64 and
arm64 and macOS arm64 and x86-64 it builds the library, checks it with that release's neoc, packages
`neoc-serde_yaml-<version>-<target>.tar.gz` (the library, `types/serde_yaml.d.luau`, `manifest.json`) and its `.sha256`,
specs each unpacked archive, and on a tag `v<version>` (Cargo.toml's) attaches them to the GitHub release. Running
`release.yml` by hand against `main` is a packaging rehearsal that publishes nothing. A release keeps every earlier one:
assets are never replaced, and the next one is the next unused `v<version>`.

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-vnd-serde-yaml-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.0 "$@"; }
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench against lua-tinyyaml, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage: 100% of src/ lines is the gate, through the features alone
kit coverage-units              # unit coverage: the same gate, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                     # instructions per call; then -- --baseline=before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change. Use a Linux
Docker (on Windows, through WSL): native modules do not build for Windows. The stories are in [`features/`](features),
their steps in [`tests/spec.rs`](tests/spec.rs), the unit tests in [`src/lib_tests.rs`](src/lib_tests.rs), and the bench
operations in [`bench/bench.lua`](bench/bench.lua) over the documents in [`bench/workloads.lua`](bench/workloads.lua).

The bench's one reference is [lua-tinyyaml](https://github.com/api7/lua-tinyyaml), a pure-Lua YAML parser pinned in
`bench/kit.toml`, under OpenResty's LuaJIT: neither OpenResty nor Lute v1.0.0 ships a YAML library to compare with.
It only reads YAML, so only decoding is compared; encoding, readers and writers have no reference and are measured only
by the unit benches' instruction counts.

What the timed comparison covers: the two parsers do not agree on every construct, so the decode workloads time a
common subset of the spec dataset. Inside a flow sequence, lua-tinyyaml reads the plain scalars `false` and `null` as
the strings `"false"` and `"null"`, where this module reads a boolean and a null. The timed document is the dataset
with those two flow items quoted (both sides then read the same strings); booleans and null in block position stay in
it and compare equal. The full dataset, flow `false` and `null` included, is what the features and unit benches run,
so native coverage is unchanged, but the timing ratio against lua-tinyyaml speaks only for the common subset. Both
sides' results are reduced to one canonical text and compared before a ratio counts; representation differences between
equal values (tinyyaml's null object, one table for an empty sequence and an empty mapping, float versus integer) are
normalised there, and nothing else is.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init` in a
clone), linked for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md) and
[fd-build](.agents/skills/fd-build/SKILL.md).

## NeoC version

This module builds against NeoC v0.3.0, pinned in four places that the kit refuses to see differ: `neoc-module` and
`neoc-module-spec` in `Cargo.toml` (`tag = "v0.3.0"`, locked in `Cargo.lock`), `ci.yml` (`native-module-ci.yml@v0.3.0`
with `neoc: 0.3.0`), `release.yml` (`native-module-release.yml@v0.3.0` with `neoc: 0.3.0`) and the kit image (`:0.3.0`).
To move to a newer NeoC, change all of them together and run `cargo update -p neoc-module -p neoc-module-spec`.

## Recovered from history

The linked-crate module this one replaces lived in `src/lib.rs` until commit `1f444cc` ("Move everything into
`_legacy`"), and in `_legacy/` after it, where it was deleted once this port passed its checks. Recover it with:

```sh
git show 1f444cc:_legacy/src/lib.rs      # the module, with its unit tests
git show 1f444cc:_legacy/Cargo.toml      # its crate
git show ca0075d:src/lib.rs              # the same source before the move
```

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
