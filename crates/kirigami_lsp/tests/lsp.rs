//! The language server over an in-memory connection.

use kirigami_lsp::{FIX_ALL, path_to_uri, serve, uri_to_path};
use lsp_server::{Connection, Message, Notification, Request, RequestId};
use serde_json::{Value, json};
use std::time::Duration;

struct Client {
    conn: Connection,
    next: i32,
}

impl Client {
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = RequestId::from(self.next);
        self.conn
            .sender
            .send(Message::Request(Request::new(
                id.clone(),
                method.into(),
                params,
            )))
            .unwrap();
        loop {
            match self.receive() {
                Message::Response(r) if r.id == id => return r.response_result.expect("no error"),
                _ => {}
            }
        }
    }

    fn notify(&self, method: &str, params: Value) {
        self.conn
            .sender
            .send(Message::Notification(Notification::new(
                method.into(),
                params,
            )))
            .unwrap();
    }

    fn receive(&self) -> Message {
        self.conn
            .receiver
            .recv_timeout(Duration::from_secs(20))
            .expect("a message from the server")
    }

    /// The next diagnostics published for `uri`.
    fn diagnostics(&self, uri: &str) -> Vec<Value> {
        loop {
            if let Message::Notification(n) = self.receive()
                && n.method == "textDocument/publishDiagnostics"
                && n.params["uri"] == uri
            {
                return n.params["diagnostics"].as_array().unwrap().clone();
            }
        }
    }
}

const OBSOLETE: &str = "REPORT zr.\r\nDATA a TYPE i.\r\nDATA b TYPE i.\r\nMOVE a TO b.\r\n";

#[test]
fn diagnostics_quickfixes_and_fix_all() {
    let dir = tempfile::tempdir().unwrap();
    // the CRLF line breaks of the text would add a finding of line_break_style,
    // the MOVE before the first event one of implicit_start_of_selection
    std::fs::write(
        dir.path().join("kirigami.toml"),
        "extends = \"all\"\n[rules.line_break_style]\nenabled = false\n\
         [rules.implicit_start_of_selection]\nenabled = false\n",
    )
    .unwrap();
    let file = dir.path().join("zr.prog.abap");
    std::fs::write(&file, OBSOLETE).unwrap();
    let root = path_to_uri(dir.path()).unwrap();
    let uri = path_to_uri(&file).unwrap();
    assert_eq!(
        uri_to_path(&uri).map(|p| std::path::absolute(p).unwrap()),
        Some(std::path::absolute(&file).unwrap())
    );
    let uri = uri.as_str().to_string();

    let (server, client) = Connection::memory();
    let thread = std::thread::spawn(move || serve(server));
    let mut c = Client {
        conn: client,
        next: 0,
    };
    let init = c.request(
        "initialize",
        json!({ "capabilities": {}, "workspaceFolders": [{ "uri": root.as_str(), "name": "w" }] }),
    );
    assert_eq!(init["serverInfo"]["name"], "kirigami");
    c.notify("initialized", json!({}));

    c.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "abap", "version": 1, "text": OBSOLETE } }),
    );
    let diagnostics = c.diagnostics(&uri);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0]["code"], "obsolete_statement");
    assert_eq!(
        diagnostics[0]["range"]["start"],
        json!({ "line": 3, "character": 0 })
    );

    let actions = c.request(
        "textDocument/codeAction",
        json!({
            "textDocument": { "uri": uri },
            "range": { "start": { "line": 3, "character": 0 }, "end": { "line": 3, "character": 0 } },
            "context": { "diagnostics": [] },
        }),
    );
    let actions = actions.as_array().unwrap();
    assert_eq!(actions.len(), 2, "{actions:?}");
    assert_eq!(actions[0]["kind"], "quickfix");
    let edit = &actions[0]["edit"]["changes"][&uri][0];
    assert_eq!(edit["newText"], "b = a.");
    assert_eq!(actions[1]["kind"], FIX_ALL);
    let all = &actions[1]["edit"]["changes"][&uri][0];
    assert_eq!(
        all["newText"],
        "REPORT zr.\r\nDATA a TYPE i.\r\nDATA b TYPE i.\r\nb = a.\r\n"
    );
    assert_eq!(all["range"]["end"], json!({ "line": 4, "character": 0 }));

    // a change parses again; a fixed buffer has no findings
    c.notify(
        "textDocument/didChange",
        json!({
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "text": "REPORT zr.\nDATA a TYPE i.\nDATA b TYPE i.\nb = a.\n" }],
        }),
    );
    assert!(c.diagnostics(&uri).is_empty());

    c.request("shutdown", Value::Null);
    c.notify("exit", Value::Null);
    thread.join().unwrap().unwrap();
}
