# Kosh Tools

Kosh Tools checks SQL syntax and lists database engines and registered packages using a local [Kosh](https://github.com/koshdb/kosh) executable. The integration works with Kosh 0.6.1 through 0.6.3 through standard input and output.

## Install in an editor

1. Install a trusted Kosh build. Check that the editor resolves `kosh` to that executable. On macOS and Linux use `command -v kosh`. On Windows use `Get-Command kosh`.
2. In a client that accepts [portable plugins](https://agent-plugins.org/), add `https://github.com/koshdb/plugins.git` as a marketplace. For a local checkout select the repository root.
3. Choose **Kosh Tools** from **koshdb**. Review the local command before enabling it. Run `list_drivers` to check the connection.

For a client with manual MCP settings, use the server entry in [mcp.json](mcp.json). Set the command to the absolute path to a trusted Kosh executable if its installation folder is outside the editor's search path. Keep `--stdio` as a separate argument. Enable only one integration per client.

## Available tools

| Tool | Input | Result |
| --- | --- | --- |
| `list_drivers` | None | Engine IDs, built-in status and package availability |
| `list_packages` | Optional nonnegative `offset` | Up to 25 listings and a continuation offset |
| `check_sql` | An engine ID and SQL up to 32 KiB | A syntax result for the selected dialect |
| `describe_schema` | Optional nonnegative `offset` | Table, column and relationship metadata from an explicitly supplied snapshot |

The default command supplies no schema. To share metadata, configure a manual server with a reviewed local catalog snapshot path as the second argument after `--stdio`. Tool calls cannot choose the file. Keep credentials, real customer data and sensitive identifiers out of editor requests. The editor may forward prompts and tool results to a remote service.

The server runs locally without creating database connections. It cannot execute SQL or install packages. A successful syntax check gives no assurance of correct results, valid permissions or safe effects. Review any query before running it elsewhere.

Disable or remove the plugin in the client to stop future launches. A manually configured server must be removed from the client's MCP settings separately.

## Verify a packaged build

The regular workspace tests run without Kosh. To test an actual build, use absolute paths to a trusted executable and the registry snapshot from the same desktop commit. Set `KOSH_DESKTOP_VERSION` to the expected desktop version when it differs from the plugin version. Run from the plugins repository root.

```sh
KOSH_DESKTOP_BIN=/path/to/kosh \
KOSH_REGISTRY_INDEX=/path/to/desktop/packaging/registry/index.json \
cargo test --locked -p kosh-plugin-sdk --test editor_tools packaged_editor_tools -- --ignored --exact
```

The test launches the configured command with a temporary home and search path. It checks the handshake, tool declarations, registry entries, SQL syntax results, rejected requests and shutdown on EOF. It skips editor installation and requires no database.
