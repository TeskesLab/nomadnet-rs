## Project

Rust port of [NomadNet](https://github.com/markqvist/NomadNet) — a mesh-network node hosting and browsing library built on the Reticulum Network Stack (`rns-core`, `rns-crypto`, `rns-net` crates).

This crate aims for **feature parity** with the Python NomadNet implementation at `https://github.com/markqvist/NomadNet`. When adding features, consult the Python source first and match its behavior.

- **Repo**: `git.teske.zip/TeskesLabOrg/nomadnet-rs`
- **MSRV**: Rust 1.75 — avoid APIs stabilized after that (e.g. no `trim_ascii`, use manual byte-level trim)

## Commands

```sh
cargo fmt --all --check          # format check (CI enforces)
cargo clippy --all-targets -- -D warnings   # lint (default features)
cargo clippy --all-targets --features serve -- -D warnings  # lint (serve feature)
cargo test --all-targets         # unit + integration tests
cargo test --all-targets --features serve   # includes binary tests
```

CI runs fmt → clippy (default) → clippy (serve) → test (default) → test (serve) → release build.

## Architecture

```
src/
├── lib.rs           # crate root, all pub exports
├── browser.rs       # NomadBrowser — fetch pages from remote nodes
├── directory.rs     # NomadDirectory — peer/node tracking, CBOR persistence
├── micron.rs        # MicronBuilder — fluent Micron page builder
├── micron_parser.rs # MicronParser — parse Micron markup → AST (MicronDocument)
├── node.rs          # NomadNode — serve pages, access control, PeerSettings
├── rrc.rs           # RRC protocol — chat hubs, CBOR envelopes, history
├── types.rs         # shared types (TrustLevel, DeliveryMethod, NodeConfig, etc.)
├── util.rs          # sanitize_name, strip_modifiers (unicode normalization)
└── bin/nomadnet-serve/  # optional binary (behind `serve` feature)
```

## Gotchas

- **`ciborium::value::Integer` wraps `i128`** — read with `let v: i128 = (*i).into();`, write with `Integer::from(u64_val)`.
- **`ciborium::Value` has no `.get()`** — it's either `Value::Map(pairs)` (a `Vec` of tuples) or `Value::Array`. Write helper functions to look up keys in the pairs vec.
- **`NomadDirectory::len()`** returns `node_entries.len()` (announced nodes), **not** peer count. Use `dir.find(&hash)` to check loaded peers.
- **Python Directory uses MessagePack** for persistence; our Rust port uses **CBOR** (intentional divergence). Integration tests only cover CBOR.
- **`sanitize_name` / `strip_modifiers`** return `None` for empty/whitespace-only input; Python returns `""`. This is intentional.
- **RRC tables** are delimited by `` `t `` on both ends (toggle). Content between two `` `t `` lines is table data.
- **`RRCHubState::new`** takes 5 args: `(hub_hash: Vec<u8>, own_hash: Vec<u8>, dest_name: Option<&str>, name: Option<&str>, nickname_fn: Arc<dyn Fn() -> Option<String> + Send + Sync>)`.
- **`RRCManager::add_hub`** takes 3 args: `(hub_hash: Vec<u8>, dest_name: Option<&str>, name: Option<&str>)`.
- **`check_page_access`** uses `metadata()` (not `exists()`) to distinguish not-found from permission errors, fails closed.
- **`PeerSettings::save_to_bytes`** returns `Result<Vec<u8>, ciborium::ser::Error<io::Error>>` — not `Vec<u8>`.

## Integration Testing

Any new feature with a Python NomadNet equivalent **must** have an interop test:

 1. Add fixture generation to `tests/integration/generate_fixtures.py`
 2. Run `python3 tests/integration/generate_fixtures.py` (uses vendored `cbor.py` from the Python repo)
 3. Add test in `tests/<module>_interop.rs`
 4. Fixtures are checked into git — CI regenerates and verifies they match

CI clones the Python NomadNet repo, regenerates fixtures, and diffs against
the checked-in versions. If they drift, CI fails.

```
tests/
├── fixtures/          # Python-generated, checked in
├── integration/
│   └── generate_fixtures.py
├── rrc_interop.rs             # 18 tests
├── directory_interop.rs       # 8 tests
├── node_interop.rs            # 11 tests
├── micron_interop.rs          # 10 tests
└── util_interop.rs            # 6 tests
```

## Coding Rules

- No hacks, workarounds, or partial solutions. If blocked, say so.
- No comments unless requested.
- Python: never use `--break-system-packages`; use a venv.
