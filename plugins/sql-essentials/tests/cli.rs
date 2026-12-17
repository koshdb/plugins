use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const PLUGIN: &str = env!("CARGO_BIN_EXE_kosh-sql-essentials");

#[test]
fn exposes_the_exact_desktop_pack_and_checks_its_version() {
    let output = Command::new(PLUGIN).arg("--manifest").output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, include_bytes!("../extension.toml"));
    let check = Command::new(PLUGIN).arg("--check").output().unwrap();
    assert!(check.status.success());
    assert_eq!(
        String::from_utf8(check.stdout).unwrap(),
        format!("sql-essentials {} OK\n", env!("CARGO_PKG_VERSION"))
    );
    for args in [&["--install"][..], &["--stdio", "extra"][..]] {
        let bad = Command::new(PLUGIN).args(args).output().unwrap();
        assert!(!bad.status.success());
        assert!(bad.stdout.is_empty());
    }
}

#[test]
fn serves_only_the_requested_snippets_and_no_diagnostics_on_stdout() {
    let mut child = Command::new(PLUGIN)
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for request in [
        json!({"id":1, "method":"describe"}),
        json!({"id":2, "method":"complete", "prefix":"", "limit":2}),
        json!({"id":3, "method":"complete", "prefix":"Gro"}),
        json!({"id":4, "method":"complete", "prefix":"missing"}),
    ] {
        writeln!(input, "{request}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let lines: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines.len(), 4);
    for (i, response) in lines.iter().enumerate() {
        assert_eq!(response["id"], i + 1);
    }
    assert_eq!(lines[0]["result"]["id"], "sql-essentials");
    assert_eq!(lines[0]["result"]["api"], 1);
    assert_eq!(lines[0]["result"]["capabilities"], json!(["complete"]));
    assert_eq!(lines[1]["result"].as_array().unwrap().len(), 2);
    assert_eq!(lines[1]["result"][0]["trigger"], "sample_rows");
    assert_eq!(lines[1]["result"][1]["trigger"], "duplicate_keys");
    assert_eq!(lines[2]["result"][0]["trigger"], "group_counts");
    assert_eq!(lines[3]["result"], json!([]));
}
