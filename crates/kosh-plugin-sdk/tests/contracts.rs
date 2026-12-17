use kosh_plugin_sdk::{
    MAX_MANIFEST_BYTES, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, MAX_RESULTS, SnippetPack, serve,
};
use serde_json::{Value, json};

const MANIFEST: &str = include_str!("../../../examples/extension.toml");

fn exchange(input: &[u8]) -> Vec<Value> {
    let mut output = Vec::new();
    serve(&SnippetPack::parse(MANIFEST).unwrap(), input, &mut output).unwrap();
    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn rejects_wrong_type_executable_fields_and_unknown_keys() {
    for extra in [
        "entry_script = 'run'",
        "entry_lua = 'run'",
        "driver = {}",
        "theme_file = 'a'",
        "unknown = 42",
    ] {
        let source = format!("{extra}\n{MANIFEST}");
        assert!(SnippetPack::parse(&source).is_err(), "{extra}");
    }
    for (old, new) in [
        ("dialect_pack", "rust_script"),
        ("basic-count", "../other"),
        ("1.0.0", "latest"),
        ("count_where", "bad trigger"),
        ("dialect = \"sql\"", "dialect = \"other\""),
    ] {
        assert!(
            SnippetPack::parse(&MANIFEST.replace(old, new)).is_err(),
            "{new}"
        );
    }
    let duplicate = MANIFEST.split_once("[[snippets]]").unwrap().1;
    assert!(
        SnippetPack::parse(&format!(
            "{MANIFEST}[[snippets]]{}",
            duplicate.replace("count_where", "COUNT_WHERE")
        ))
        .is_err()
    );
    assert!(SnippetPack::parse(&" ".repeat(MAX_MANIFEST_BYTES + 1)).is_err());
}

#[test]
fn respects_enabled_flag_and_case_insensitive_prefix() {
    let pack = SnippetPack::parse(MANIFEST).unwrap();
    assert_eq!(pack.complete("COUNT_", 1)[0].trigger, "count_where");
    assert!(pack.complete("where", 1).is_empty());
    assert!(pack.complete("count_", 0).is_empty());
    let off = SnippetPack::parse(&MANIFEST.replace("enabled = true", "enabled = false")).unwrap();
    assert!(off.complete("", 1).is_empty());
}

#[test]
fn malformed_or_unsupported_requests_do_not_echo_input_or_poison_the_stream() {
    let replies = exchange(
        concat!(
            "invalid\n",
            "{\"method\":\"describe\",\"id\":1,\"extra\":\"private\"}\n",
            "{\"method\":\"execute\",\"id\":2,\"sql\":\"private\"}\n",
            "{\"method\":\"complete\",\"id\":3,\"prefix\":\"private text\"}\n",
            "{\"method\":\"complete\",\"id\":4,\"prefix\":\"\",\"limit\":0}\n",
            "{\"method\":\"complete\",\"id\":5,\"prefix\":\"\",\"limit\":17}\n",
            "{\"method\":\"describe\",\"id\":6}\n"
        )
        .as_bytes(),
    );
    assert_eq!(replies.len(), 7);
    for response in &replies[..3] {
        assert_eq!(*response, json!({"id":null, "error":"invalid_request"}));
    }
    for (id, response) in replies.iter().enumerate().take(6).skip(3) {
        assert_eq!(*response, json!({"id":id, "error":"invalid_parameters"}));
    }
    assert_eq!(replies[6]["result"]["id"], "basic-count");
    assert!(!format!("{replies:?}").contains("private"));
}

#[test]
fn enforces_frame_boundaries_before_parsing_and_stops_on_unsynchronized_data() {
    let valid = br#"{"id":1,"method":"describe"}"#;
    assert_eq!(
        exchange(valid),
        [json!({"id":null, "error":"invalid_frame"})]
    );
    let mut padded = valid.to_vec();
    padded.resize(MAX_REQUEST_BYTES - 1, b' ');
    padded.push(b'\n');
    assert_eq!(exchange(&padded)[0]["id"], 1);
    padded.insert(0, b' ');
    padded.extend_from_slice(valid);
    padded.push(b'\n');
    assert_eq!(
        exchange(&padded),
        [json!({"id":null, "error":"invalid_frame"})]
    );
    assert!(exchange(b"").is_empty());
}

#[test]
fn largest_escaped_batch_fits_a_single_reply() {
    let header = MANIFEST.split_once("[[snippets]]").unwrap().0;
    let mut source = header.to_string();
    for i in 0..=MAX_RESULTS {
        let body = "\\".repeat(1024);
        let label = "\"".repeat(120);
        source.push_str(&format!(
            "[[snippets]]\ndialect='sql'\ntrigger='key_{i}'\nlabel='{label}'\nbody='{body}'\n"
        ));
    }
    let pack = SnippetPack::parse(&source).unwrap();
    assert_eq!(pack.complete("", usize::MAX).len(), MAX_RESULTS);
    let mut output = Vec::new();
    serve(
        &pack,
        &b"{\"id\":0,\"method\":\"complete\",\"prefix\":\"\"}\n"[..],
        &mut output,
    )
    .unwrap();
    assert!(output.len() <= MAX_RESPONSE_BYTES);
    assert_eq!(output.last(), Some(&b'\n'));
    let response: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(response["result"].as_array().unwrap().len(), MAX_RESULTS);
}
