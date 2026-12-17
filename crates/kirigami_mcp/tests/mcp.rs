//! The MCP server, message by message.

use kirigami_mcp::Server;
use serde_json::{Value, json};

fn call(server: &mut Server, id: i64, method: &str, params: Value) -> Value {
    server
        .handle(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
        .expect("a reply")
}

fn tool(server: &mut Server, name: &str, arguments: Value) -> (String, bool) {
    let reply = call(
        server,
        9,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    );
    let result = &reply["result"];
    (
        result["content"][0]["text"].as_str().unwrap().to_string(),
        result["isError"].as_bool().unwrap(),
    )
}

const OBSOLETE: &str =
    "REPORT zr.\nDATA a TYPE i.\nDATA b TYPE i.\nSTART-OF-SELECTION.\n  MOVE a TO b.\n";

#[test]
fn handshake_and_tool_list() {
    let mut server = Server::new(std::env::temp_dir());
    let init = call(
        &mut server,
        1,
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }),
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "kirigami");
    assert!(
        server
            .handle(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .is_none()
    );
    let unknown = call(
        &mut server,
        2,
        "initialize",
        json!({ "protocolVersion": "1999-01-01" }),
    );
    assert_eq!(
        unknown["result"]["protocolVersion"],
        kirigami_mcp::PROTOCOL_VERSIONS[0]
    );
    let list = call(&mut server, 3, "tools/list", json!({}));
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["check", "fix", "model", "rules", "rule"]);
    assert_eq!(
        call(&mut server, 4, "nope", json!({}))["error"]["code"],
        -32601
    );
    assert_eq!(
        server.handle_line("{").unwrap()["error"]["code"].clone(),
        json!(-32700)
    );
}

#[test]
fn check_and_fix_source_and_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("kirigami.toml"), "extends = \"all\"\n").unwrap();
    let mut server = Server::new(dir.path().to_path_buf());

    let (text, is_error) = tool(
        &mut server,
        "check",
        json!({ "source": OBSOLETE, "filename": "zr.prog.abap" }),
    );
    assert!(!is_error);
    assert!(
        text.contains("zr.prog.abap:5:3: warning obsolete_statement"),
        "{text}"
    );
    assert!(text.contains("next: Replace with an assignment"), "{text}");

    let (text, _) = tool(
        &mut server,
        "fix",
        json!({ "source": OBSOLETE, "filename": "zr.prog.abap" }),
    );
    assert!(
        text.starts_with("applied 1 fixes\n\nfixed source:\nREPORT zr."),
        "{text}"
    );
    assert!(text.contains("b = a.\n"), "{text}");

    std::fs::write(dir.path().join("zr.prog.abap"), OBSOLETE).unwrap();
    let (text, _) = tool(&mut server, "check", json!({ "format": "json" }));
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["summary"]["warnings"], 1);
    let (text, _) = tool(&mut server, "fix", json!({ "paths": ["zr.prog.abap"] }));
    assert!(text.starts_with("applied 1 fixes in 1 files"), "{text}");
    let fixed = std::fs::read_to_string(dir.path().join("zr.prog.abap")).unwrap();
    assert!(fixed.ends_with("b = a.\n"));
}

#[test]
fn rules_and_errors() {
    let mut server = Server::new(std::env::temp_dir());
    let (text, _) = tool(&mut server, "rules", json!({}));
    assert!(text.contains("obsolete_statement"));
    let (text, _) = tool(&mut server, "rule", json!({ "id": "line_length" }));
    assert!(text.starts_with("line_length: "), "{text}");
    let (text, is_error) = tool(&mut server, "rule", json!({ "id": "nope" }));
    assert!(is_error);
    assert!(text.contains("unknown rule"));
    let (_, is_error) = tool(&mut server, "check", json!({ "source": "x" }));
    assert!(is_error);
}

#[test]
fn model_tool() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/model");
    let mut server = Server::new(root);
    let (text, is_error) = tool(&mut server, "model", json!({}));
    assert!(!is_error, "{text}");
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["version"], 1);
    assert!(json["objects"].as_array().unwrap().len() > 5);
}
