//! The MCP server of kirigami (FR-34): the Model Context Protocol over
//! stdio, newline-delimited JSON-RPC 2.0, for AI agents that write ABAP.
//!
//! Tools:
//! - `check`: findings for files and folders, or for source text with a
//!   file name, in the `agent` format or as JSON;
//! - `fix`: applies the safe fixes to source text (returns the fixed text)
//!   or to files (writes them), with the remaining findings;
//! - `rules`, `rule`: the rule list and the documentation of one rule;
//! - `model`: the machine-readable model of the project (`kirigami
//!   model`), as JSON.
//!
//! The configuration is the `kirigami.toml` found from the first path, the
//! file name of the source, or the working directory.

use kirigami_engine::{Config, Format, Input, collect, discover, render};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// The protocol versions this server speaks, newest first.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Runs the server on stdin and stdout until stdin ends.
pub fn run() -> Result<(), String> {
    let mut server = Server::new(std::env::current_dir().map_err(|e| e.to_string())?);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = server.handle_line(&line) {
            writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The state of a session.
#[derive(Debug)]
pub struct Server {
    cwd: PathBuf,
}

fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } })
}

fn text_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

impl Server {
    /// A server that resolves relative paths against `cwd`.
    pub fn new(cwd: PathBuf) -> Server {
        Server { cwd }
    }

    /// Handles one line of JSON-RPC; `None` for notifications.
    pub fn handle_line(&mut self, line: &str) -> Option<Value> {
        match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) => {
                let replies: Vec<Value> =
                    batch.into_iter().filter_map(|m| self.handle(m)).collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Ok(message) => self.handle(message),
            Err(e) => Some(error(Value::Null, -32700, format!("parse error: {e}"))),
        }
    }

    /// Handles one JSON-RPC message; `None` for notifications and responses.
    pub fn handle(&mut self, message: Value) -> Option<Value> {
        let id = message.get("id").cloned()?;
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            return None; // a response to a request of ours; there are none
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "initialize" => Ok(self.initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => self.call(&params),
            "resources/list" => Ok(json!({ "resources": [] })),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            other => Err((-32601, format!("method not found: {other}"))),
        };
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => error(id, code, message),
        })
    }

    fn initialize(&self, params: &Value) -> Value {
        let requested = params.get("protocolVersion").and_then(Value::as_str);
        let version = requested
            .filter(|v| PROTOCOL_VERSIONS.contains(v))
            .unwrap_or(PROTOCOL_VERSIONS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "kirigami", "version": kirigami_engine::report::VERSION },
            "instructions": "kirigami lints ABAP and CDS sources in the abapGit format \
                (names like zcl_foo.clas.abap, zi_travel.ddls.asddls). Call `check` after \
                writing ABAP, apply `fix` for safe fixes, and read `rule` for what a finding \
                means and how to suppress it.",
        })
    }

    fn call(&mut self, params: &Value) -> Result<Value, (i64, String)> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or((-32602, "tools/call needs a name".to_string()))?;
        let args = params.get("arguments").cloned().unwrap_or(json!({}));
        let outcome = match name {
            "check" => self.check(&args),
            "fix" => self.fix(&args),
            "model" => self.model(&args),
            "rules" => Ok(kirigami_engine::docs::rule_table()),
            "rule" => match args.get("id").and_then(Value::as_str) {
                Some(id) => kirigami_engine::docs::rule_doc(id),
                None => Err("`rule` needs an `id`".into()),
            },
            other => return Err((-32602, format!("unknown tool `{other}`"))),
        };
        Ok(match outcome {
            Ok(text) => text_result(text, false),
            Err(e) => text_result(format!("error: {e}"), true),
        })
    }

    fn path(&self, p: &str) -> PathBuf {
        let p = Path::new(p);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.cwd.join(p)
        }
    }

    /// The configuration for a start path, with Git dependencies resolved.
    fn config(&self, start: &Path) -> Result<(Config, Vec<String>), String> {
        let dir = if start.is_dir() {
            start.to_path_buf()
        } else {
            start
                .parent()
                .map_or_else(|| self.cwd.clone(), Path::to_path_buf)
        };
        let resolved = Config::resolve(&dir, true, &self.cwd).map_err(|e| e.to_string())?;
        let mut warnings: Vec<String> = resolved
            .warnings
            .iter()
            .map(|w| format!("not imported: {w}"))
            .collect();
        if let (Some(json), Some(toml)) = (&resolved.imported_from, &resolved.written) {
            warnings.push(format!(
                "no kirigami.toml found; imported {} into {}",
                json.display(),
                toml.display()
            ));
        }
        warnings.extend(resolved.write_error.clone());
        let mut config = resolved.config;
        warnings.extend(kirigami_engine::deps::resolve(
            &mut config,
            &kirigami_engine::deps::default_cache_dir(),
        ));
        Ok((config, warnings))
    }

    /// The configuration and inputs for `paths` or `source` with `filename`.
    fn inputs(&self, args: &Value) -> Result<(Config, Vec<Input>, Vec<String>, bool), String> {
        let source = args.get("source").and_then(Value::as_str);
        let paths: Vec<PathBuf> = args
            .get("paths")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(|p| self.path(p))
                    .collect()
            })
            .unwrap_or_default();
        match source {
            Some(source) => {
                let filename = args.get("filename").and_then(Value::as_str).ok_or(
                    "`source` needs a `filename` in the abapGit format, such as zcl_foo.clas.abap",
                )?;
                let file = self.path(filename);
                let (config, warnings) = self.config(&file)?;
                let mut inputs = vec![discover::input_for(
                    &config,
                    &file,
                    source.as_bytes().to_vec(),
                )];
                inputs.extend(collect(&config, &[]).map_err(|e| e.to_string())?);
                Ok((config, inputs, warnings, true))
            }
            None => {
                let paths = if paths.is_empty() {
                    vec![self.cwd.clone()]
                } else {
                    paths
                };
                let (config, warnings) = self.config(&paths[0])?;
                let inputs = collect(&config, &paths).map_err(|e| e.to_string())?;
                Ok((config, inputs, warnings, false))
            }
        }
    }

    fn check(&self, args: &Value) -> Result<String, String> {
        let (config, inputs, warnings, _) = self.inputs(args)?;
        let format = match args.get("format").and_then(Value::as_str) {
            None | Some("agent") => Format::Agent,
            Some("json") => Format::Json,
            Some(other) => return Err(format!("unknown format `{other}`, expected agent or json")),
        };
        let report = kirigami_engine::check(&config, inputs);
        Ok(with_warnings(
            render(format, &report, &config, false),
            &warnings,
        ))
    }

    fn model(&self, args: &Value) -> Result<String, String> {
        let (config, inputs, warnings, _) = self.inputs(args)?;
        let mut options = kirigami_engine::ModelOptions {
            statements: args.get("statements").and_then(Value::as_bool) == Some(true),
            root_package: args
                .get("root_package")
                .and_then(Value::as_str)
                .map(str::to_string),
            ..Default::default()
        };
        if let Some(path) = &config.catalog {
            options.catalog = Some(kirigami_engine::model::Catalog::load(
                &config.root.join(path),
            )?);
            options.catalog_path = Some(path.display().to_string().replace('\\', "/"));
        }
        let model = kirigami_engine::model::model(&config, inputs, &options);
        Ok(with_warnings(
            kirigami_engine::model::render(&model),
            &warnings,
        ))
    }

    fn fix(&self, args: &Value) -> Result<String, String> {
        let (config, inputs, warnings, from_source) = self.inputs(args)?;
        let original = inputs.first().map(|i| i.bytes.clone()).unwrap_or_default();
        let outcome = kirigami_engine::fix(&config, inputs);
        let remaining = render(Format::Agent, &outcome.report, &config, false);
        if from_source {
            let fixed = outcome.files.first().map_or(original, |f| f.fixed.clone());
            let fixed = String::from_utf8_lossy(&fixed);
            return Ok(with_warnings(
                format!(
                    "applied {} fixes\n\nfixed source:\n{fixed}\n\nremaining findings:\n{remaining}",
                    outcome.applied()
                ),
                &warnings,
            ));
        }
        let mut written = Vec::new();
        for f in &outcome.files {
            std::fs::write(&f.path, &f.fixed)
                .map_err(|e| format!("cannot write {}: {e}", f.path))?;
            written.push(format!("{} ({} fixes)", f.path, f.applied));
        }
        Ok(with_warnings(
            format!(
                "applied {} fixes in {} files{}\n\nremaining findings:\n{remaining}",
                outcome.applied(),
                written.len(),
                if written.is_empty() {
                    String::new()
                } else {
                    format!(":\n{}", written.join("\n"))
                }
            ),
            &warnings,
        ))
    }
}

fn with_warnings(text: String, warnings: &[String]) -> String {
    if warnings.is_empty() {
        return text;
    }
    let mut out: String = warnings.iter().map(|w| format!("warning: {w}\n")).collect();
    out.push_str(&text);
    out
}

/// The tools with their input schemas.
pub fn tools() -> Value {
    let target = json!({
        "paths": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Files and folders in the abapGit format; the working directory by default."
        },
        "source": {
            "type": "string",
            "description": "Source text to use instead of files."
        },
        "filename": {
            "type": "string",
            "description": "With `source`: the file name in the abapGit format, such as zcl_foo.clas.abap or zi_travel.ddls.asddls; it decides the object and language."
        }
    });
    let mut check = target.clone();
    check["format"] = json!({
        "type": "string",
        "enum": ["agent", "json"],
        "description": "agent (default): one finding per line with the next step; json: the JSON report."
    });
    json!([
        {
            "name": "check",
            "title": "Lint ABAP and CDS",
            "description": "Lints ABAP and CDS sources (files, folders or source text) with the project's kirigami.toml and returns the findings with the next step for each.",
            "inputSchema": { "type": "object", "properties": check },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": "fix",
            "title": "Apply safe fixes",
            "description": "Applies the safe fixes of the findings. With `source` it returns the fixed text; with `paths` it rewrites the files. Returns the remaining findings.",
            "inputSchema": { "type": "object", "properties": target },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": "model",
            "title": "Model the project",
            "description": "The machine-readable model of the project as JSON (schema docs/schema/model.schema.json): objects with packages, sizes and parse statistics, per-procedure metrics, references (calls, inheritance, database access, RFC, dynamic), CDS and access-control facts, reachability from entry points and security facts.",
            "inputSchema": { "type": "object", "properties": {
                "paths": target["paths"].clone(),
                "statements": { "type": "boolean", "description": "Add the statement stream of every file." },
                "root_package": { "type": "string", "description": "The name of the topmost package, for the names of subpackages." }
            } },
            "annotations": { "readOnlyHint": true, "idempotentHint": true, "openWorldHint": false }
        },
        {
            "name": "rules",
            "title": "List rules",
            "description": "Lists all rules with group, default severity and the profiles that enable them.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        },
        {
            "name": "rule",
            "title": "Explain a rule",
            "description": "The documentation of one rule: what it finds, bad and good example, options, pragma or pseudo comment to suppress it, default configuration.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string", "description": "The rule ID, such as obsolete_statement." } },
                "required": ["id"]
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false }
        }
    ])
}
