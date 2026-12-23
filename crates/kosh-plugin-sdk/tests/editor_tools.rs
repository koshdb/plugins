use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime},
};

const MARKET: &str = include_str!("../../../.agents/plugins/marketplace.json");
const PLUGIN: &str = include_str!("../../../plugins/kosh-tools/plugin.json");
const MCP: &str = include_str!("../../../plugins/kosh-tools/mcp.json");

fn editor_plugin() -> Value {
    let catalog: Value = serde_json::from_str(MARKET).unwrap();
    assert_eq!(catalog["name"], "koshdb");
    let plugin: Value = serde_json::from_str(PLUGIN).unwrap();
    let entries = catalog["plugins"].as_array().unwrap();
    let matching: Vec<_> = entries
        .iter()
        .filter(|entry| entry["name"] == "kosh-tools")
        .collect();
    assert_eq!(matching.len(), 1);
    let entry = matching[0];
    assert_eq!(entry["name"], plugin["name"]);
    assert_eq!(
        plugin["$schema"],
        "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"
    );
    assert_eq!(entry["source"]["source"], "local");
    assert_eq!(entry["policy"]["installation"], "AVAILABLE");
    assert_eq!(entry["source"]["path"], "./plugins/kosh-tools");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(entry["source"]["path"].as_str().unwrap());
    assert_eq!(
        fs::read_to_string(root.join("plugin.json")).unwrap(),
        PLUGIN
    );
    assert_eq!(fs::read_to_string(root.join("mcp.json")).unwrap(), MCP);
    semver::Version::parse(plugin["version"].as_str().unwrap()).unwrap();
    plugin
}

fn editor_server() -> Value {
    let mut config: Value = serde_json::from_str(MCP).unwrap();
    assert_eq!(
        config,
        json!({
            "$schema": "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json",
            "mcpServers": {
                "kosh": {"type": "stdio", "command": "kosh", "args": ["--stdio"]}
            }
        })
    );
    config["mcpServers"]["kosh"].take()
}

#[test]
fn catalog_points_to_the_packaged_editor_integration() {
    editor_plugin();
}

#[test]
fn editor_server_requires_no_credentials_or_catalog() {
    editor_server();
}

struct Profile(PathBuf);

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn launch(executable: &Path) -> (Profile, Child) {
    let server = editor_server();
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("kosh-tools-{}-{nonce}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let profile = Profile(root.clone());
    let bin = root.join("bin");
    fs::create_dir(&bin).unwrap();
    let command = server["command"].as_str().unwrap();
    let packaged = bin.join(format!("{command}{}", env::consts::EXE_SUFFIX));
    #[cfg(unix)]
    std::os::unix::fs::symlink(fs::canonicalize(executable).unwrap(), &packaged).unwrap();
    #[cfg(windows)]
    fs::copy(executable, &packaged).unwrap();

    let mut process = Command::new(command);
    process.env_clear().current_dir(&root).env("PATH", &bin);
    for key in [
        "HOME",
        "USERPROFILE",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "APPDATA",
        "LOCALAPPDATA",
        "TMPDIR",
        "TEMP",
        "TMP",
    ] {
        process.env(key, &root);
    }
    #[cfg(windows)]
    process.env("SystemRoot", env::var_os("SystemRoot").unwrap());
    let child = process
        .args(
            server["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|arg| arg.as_str().unwrap()),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    (profile, child)
}

fn check_schema(list: Value) {
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 4);
    for name in [
        "list_drivers",
        "list_packages",
        "check_sql",
        "describe_schema",
    ] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == name)
            .expect("missing tool");
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        assert_eq!(tool["annotations"]["openWorldHint"], false);
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        assert_eq!(schema["additionalProperties"], false);
        if name == "check_sql" {
            assert_eq!(schema["required"], json!(["engine", "sql"]));
            assert_eq!(schema["properties"]["sql"]["maxLength"], 32768);
        }
    }
}

fn check_session(mut input: ChildStdin, output: ChildStdout, version: &str, entries: &[Value]) {
    let mut output = BufReader::new(output).lines();
    // Read each reply while stdin is open. A server that only flushes on exit must fail.
    let mut id = 0;
    let mut request = |method: &str, params: Value| {
        id += 1;
        let message = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        writeln!(input, "{message}").unwrap();
        let line = output.next().expect("server closed stdout").unwrap();
        let mut reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["jsonrpc"], "2.0");
        assert_eq!(reply["id"], id);
        assert!(reply.get("result").is_some(), "{method} failed: {reply}");
        if method == "initialize" {
            let ready = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
            writeln!(input, "{ready}").unwrap();
        }
        reply["result"].take()
    };
    let init = request(
        "initialize",
        json!({
            "protocolVersion":"2025-11-25","capabilities":{},
            "clientInfo":{"name":"local","version":"1"}
        }),
    );
    assert_eq!(init["protocolVersion"], "2025-11-25");
    assert_eq!(init["serverInfo"], json!({"name":"kosh","version":version}));
    assert!(init["capabilities"]["tools"].is_object());

    check_schema(request("tools/list", json!({})));
    let mut call = |name: &str, args: Value, error: bool| {
        let result = request("tools/call", json!({"name":name,"arguments":args}));
        assert_eq!(result["isError"], error, "{name}: {result}");
        let content = &result["content"][0];
        assert_eq!(content["type"], "text");
        let text = content["text"].as_str().unwrap();
        if error {
            assert!(!text.is_empty());
            Value::Null
        } else {
            serde_json::from_str(text).unwrap()
        }
    };
    let response = call("list_drivers", json!({}), false);
    let drivers = response.as_array().unwrap();
    let has_s3 = semver::Version::parse(version).unwrap() >= semver::Version::new(0, 6, 3);
    assert_eq!(drivers.len(), if has_s3 { 12 } else { 11 });
    assert_eq!(
        drivers
            .iter()
            .any(|d| d["id"] == "s3" && d["included"] == false),
        has_s3
    );
    assert!(
        drivers
            .iter()
            .any(|d| d["id"] == "mysql" && d["included"] == true)
    );
    for start in (0..entries.len()).step_by(25) {
        let page = call("list_packages", json!({"offset":start}), false);
        let end = (start + 25).min(entries.len());
        let actual = page["entries"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            end - start,
            "registry length differs at offset {start}"
        );
        for (listing, expected) in actual.iter().zip(&entries[start..end]) {
            assert_eq!(
                listing, expected,
                "registry mismatch for {}",
                expected["id"]
            );
        }
        assert_eq!(
            page["nextOffset"],
            json!((end < entries.len()).then_some(end))
        );
    }
    for (sql, valid) in [("SELECT 42", true), ("SELECT )", false)] {
        let checked = call("check_sql", json!({"engine":"sqlite","sql":sql}), false);
        assert_eq!(checked["valid"], valid);
    }
    call("describe_schema", json!({}), true);
    call("execute_sql", json!({"sql":"SELECT 1"}), true);
    drop(input);
    assert!(output.next().is_none(), "unexpected output during shutdown");
}

#[test]
#[ignore = "requires KOSH_DESKTOP_BIN and its KOSH_REGISTRY_INDEX"]
fn packaged_editor_tools() {
    let plugin = editor_plugin();
    let version = env::var("KOSH_DESKTOP_VERSION")
        .unwrap_or_else(|_| plugin["version"].as_str().unwrap().to_owned());
    semver::Version::parse(&version).expect("expected desktop version must be valid semver");
    let executable =
        env::var_os("KOSH_DESKTOP_BIN").expect("set KOSH_DESKTOP_BIN to a trusted Kosh executable");
    let index = env::var_os("KOSH_REGISTRY_INDEX")
        .expect("set KOSH_REGISTRY_INDEX to packaging/registry/index.json");
    let registry: Value =
        serde_json::from_slice(&fs::read(index).expect("read the matching registry index"))
            .unwrap();
    assert_eq!(registry["schemaVersion"], 1);
    let entries = registry["entries"].as_array().unwrap();
    assert!(!entries.is_empty());

    let (_profile, mut child) = launch(Path::new(&executable));
    let input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    thread::scope(|scope| {
        scope.spawn(|| check_session(input, output, &version, entries));

        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "server exited with {status}");
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                child.wait().unwrap();
                panic!("server failed to respond or shut down within 10 seconds");
            }
            thread::sleep(Duration::from_millis(10));
        }
    });
}
