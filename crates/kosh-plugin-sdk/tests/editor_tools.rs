use serde_json::{Value, json};
use std::path::Path;

const MARKET: &str = include_str!("../../../.agents/plugins/marketplace.json");
const PLUGIN: &str = include_str!("../../../plugins/kosh-tools/plugin.json");
const MCP: &str = include_str!("../../../plugins/kosh-tools/mcp.json");

#[test]
fn catalog_points_to_the_packaged_editor_integration() {
    let catalog: Value = serde_json::from_str(MARKET).unwrap();
    let plugin: Value = serde_json::from_str(PLUGIN).unwrap();
    let entries = catalog["plugins"].as_array().unwrap();
    let matching: Vec<_> = entries
        .iter()
        .filter(|entry| entry["name"] == "kosh-tools")
        .collect();
    assert_eq!(matching.len(), 1);
    let entry = matching[0];
    assert_eq!(entry["name"], plugin["name"]);
    assert_eq!(entry["source"]["source"], "local");
    assert_eq!(entry["policy"]["installation"], "AVAILABLE");
    assert_eq!(entry["source"]["path"], "./plugins/kosh-tools");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(entry["source"]["path"].as_str().unwrap());
    assert_eq!(
        std::fs::read_to_string(root.join("plugin.json")).unwrap(),
        PLUGIN
    );
    semver::Version::parse(plugin["version"].as_str().unwrap()).unwrap();
}

#[test]
fn editor_server_launches_without_credentials_or_a_catalog() {
    let config: Value = serde_json::from_str(MCP).unwrap();
    assert_eq!(
        config,
        json!({
            "$schema": "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json",
            "mcpServers": {
                "kosh": {"type": "stdio", "command": "kosh", "args": ["--stdio"]}
            }
        })
    );
}
