# Contributing a Kosh plugin

## Make a data pack

Start with [examples/extension.toml](examples/extension.toml). Change the pack ID, author, version, description and snippet text. Review the data locally with the Rust validator.

```sh
cargo run --locked -p kosh-plugin-sdk --example check-pack < examples/extension.toml
```

Keep the UTF-8 manifest under 64 KiB. The SDK accepts `kind = "dialect_pack"`, an explicit `enabled` flag and 1 to 64 SQL snippets. Unknown fields, scripts, driver commands and theme files are rejected. The validator checks structure and size. It cannot prove that SQL text is safe to execute.

- Use a lowercase alphanumeric ID with single hyphens between words, up to 64 bytes. Use a semantic version of up to 64 bytes.
- Give each snippet a unique trigger up to 64 bytes, consisting of ASCII letters, digits and underscores. Matching ignores ASCII case.
- Keep names, authors and labels within 120 bytes, descriptions within 512 bytes and snippet bodies within 1,024 bytes. Use placeholders in place of personal or production data.

Third-party authors maintain their own source repositories. Submit a registration request to [koshdb/registry](https://github.com/koshdb/registry) using its current contribution instructions. Include the source revision, license, compatibility and verification information. Registration alone cannot grant permission to execute a program. Database driver development belongs in [koshdb/drivers](https://github.com/koshdb/drivers).

## Build a native provider

For local host development, use [SQL Essentials](plugins/sql-essentials/src/main.rs) as the executable example. Create a new crate, add `kosh-plugin-sdk` as a path dependency during development and place the manifest alongside the crate's Cargo.toml. The smallest provider is

```rust
use kosh_plugin_sdk::{SnippetPack, serve};
use std::io;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pack = SnippetPack::parse(include_str!("../extension.toml"))?;
    serve(&pack, io::stdin().lock(), io::stdout().lock())?;
    Ok(())
}
```

## Check an official change

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
```

Keep the SQL Essentials package version aligned with its manifest. A pack update requires a new version and a reviewed refresh of the pinned desktop and website copies. Keep the file in UTF-8 with LF line endings so digests agree. CI only builds and tests. It has no publishing step.
