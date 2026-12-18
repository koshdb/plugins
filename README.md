# Kosh plugins

[**Kosh Tools**](plugins/kosh-tools) connects an editor to the local Rust executable for offline SQL checks and package discovery. The [portable marketplace](.agents/plugins/marketplace.json) includes this integration for Kosh 0.6.1 preview builds.

SQL Essentials adds three editable SQL snippets to [Kosh](https://github.com/koshdb/kosh). This workspace owns the [pack manifest](plugins/sql-essentials/extension.toml), the Rust [completion SDK](crates/kosh-plugin-sdk) and a standalone native provider for testing editor integrations. It builds without a database server or the desktop workspace.

| Trigger | Inserts |
| --- | --- |
| `sample_rows` | A 25-row preview |
| `duplicate_keys` | Groups with duplicate values |
| `group_counts` | A frequency table ordered by count |

Replace the example table and column names before running a snippet. Review SQL in the editor first.

## Desktop compatibility

The Kosh 0.6 development build consumes a copy of `plugins/sql-essentials/extension.toml` through its existing data-only extension loader. Choose **Marketplace → Extensions → SQL Essentials** to enable it in that build. The desktop does not start the native provider. Its stdio protocol is available for host development and testing here.

## Run locally

Use stable Rust with edition 2024 support. Build once and run the provider from the repository root.

```sh
cargo build --locked --release -p kosh-sql-essentials
target/release/kosh-sql-essentials --check
target/release/kosh-sql-essentials --manifest
printf '%s\n' '{"id":1,"method":"complete","prefix":"dup"}' | target/release/kosh-sql-essentials --stdio
```

`--manifest` writes the exact embedded TOML. `--check` validates the manifest and its package ID and version. The provider performs no database operations, network requests or installation steps.

## Completion protocol v1

Start the process with `--stdio`. Write one UTF-8 JSON object per line and read one reply before sending the next. Close stdin to stop. Each request carries an unsigned 32-bit `id` that the response echoes.

```json
{"id":1,"method":"describe"}
```

The `result` object contains `api`, `id`, `name`, `version`, `description`, `enabled` and `capabilities`. Check the API version and pack identity before requesting suggestions.

```json
{"id":2,"method":"complete","prefix":"sample","limit":1}
```

```json
{"id":2,"result":[{"dialect":"sql","trigger":"sample_rows","label":"Preview 25 rows","body":"SELECT * FROM table_name LIMIT 25;"}]}
```

- Send only the identifier prefix, up to 64 ASCII letters, digits or underscores. Empty prefixes list suggestions in declaration order. Matching ignores ASCII case. The optional limit ranges from 1 to 16 and defaults to 16.
- Requests are limited to 4,096 bytes and replies to 65,536 bytes, including the final newline. An oversized or unterminated line returns `invalid_frame` with a null ID and ends the stream.
- Unknown fields, methods and malformed JSON return `{"id":null,"error":"invalid_request"}`. A bad limit or prefix returns `invalid_parameters` with its request ID.

Native programs run with their process permissions. A narrow protocol cannot sandbox independent third-party executables. Keep credentials, workspace text and connection details out of requests. A host must validate replies and enforce its own deadlines and permissions.

See [Contributing](CONTRIBUTING.md) for a minimal pack, checks and the registry submission process. The workspace is licensed under [Apache 2.0](LICENSE).
