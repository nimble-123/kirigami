//! The language server of kirigami (FR-35, ARCHITECTURE 6.2).
//!
//! It speaks LSP over stdio with full text synchronization. At start it
//! reads `kirigami.toml` of the workspace and parses every file of the
//! workspace once; a change parses only the changed buffer and checks the
//! files of its abapGit object against the registry of all files. Fixes of
//! the rules become quickfixes, and `source.fixAll.kirigami` applies every
//! safe fix of a file.

mod uri;

use abap_syntax::{LineIndex, Position as SrcPosition, Severity};
use kirigami_engine::{Config, Report, Workspace, collect, discover, fix};
use lsp_server::{Connection, ExtractError, Message, Notification, Request, RequestId, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument, DidOpenTextDocument,
    DidSaveTextDocument, Notification as _, PublishDiagnostics, ShowMessage,
};
use lsp_types::request::{CodeActionRequest, Request as _};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOptions, CodeActionOrCommand, CodeActionParams,
    CodeActionProviderCapability, Diagnostic, DiagnosticSeverity, InitializeParams, MessageType,
    NumberOrString, Position, PublishDiagnosticsParams, Range, ServerCapabilities, ServerInfo,
    ShowMessageParams, TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions,
    TextDocumentSyncSaveOptions, TextEdit, Uri, WorkspaceEdit,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub use uri::{path_to_uri, uri_to_path};

/// The code action kind of "fix all".
pub const FIX_ALL: &str = "source.fixAll.kirigami";

/// Runs the server on stdin and stdout until the client exits.
pub fn run() -> Result<(), String> {
    let (connection, io) = Connection::stdio();
    let served = serve(connection);
    // the writer thread flushes what is still queued, also after an error
    let joined = io.join().map_err(|e| e.to_string());
    served.and(joined)
}

/// Runs the server on a connection until the client exits.
pub fn serve(connection: Connection) -> Result<(), String> {
    let (id, params) = connection.initialize_start().map_err(|e| e.to_string())?;
    let params: InitializeParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Options(
            TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(TextDocumentSyncKind::FULL),
                save: Some(TextDocumentSyncSaveOptions::Supported(true)),
                ..TextDocumentSyncOptions::default()
            },
        )),
        code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
            code_action_kinds: Some(vec![CodeActionKind::QUICKFIX, CodeActionKind::new(FIX_ALL)]),
            ..CodeActionOptions::default()
        })),
        ..ServerCapabilities::default()
    };
    let result = serde_json::json!({
        "capabilities": capabilities,
        "serverInfo": ServerInfo {
            name: "kirigami".into(),
            version: Some(kirigami_engine::report::VERSION.into()),
        },
    });
    connection
        .initialize_finish(id, result)
        .map_err(|e| e.to_string())?;

    let root = root_of(&params);
    let mut server = Server::new(&connection, root);
    server.load();
    for message in &connection.receiver {
        match message {
            Message::Request(req) => {
                if connection
                    .handle_shutdown(&req)
                    .map_err(|e| e.to_string())?
                {
                    return Ok(());
                }
                server.request(req);
            }
            Message::Notification(n) => server.notification(n),
            Message::Response(_) => {}
        }
    }
    Ok(())
}

#[allow(deprecated)] // root_uri for clients without workspace folders
fn root_of(params: &InitializeParams) -> PathBuf {
    params
        .workspace_folders
        .as_ref()
        .and_then(|f| f.first())
        .and_then(|f| uri_to_path(&f.uri))
        .or_else(|| params.root_uri.as_ref().and_then(uri_to_path))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

struct Server<'c> {
    connection: &'c Connection,
    root: PathBuf,
    config: Config,
    workspace: Workspace,
    /// Open buffers by path.
    open: HashMap<String, Uri>,
    /// The last diagnostics per path, with the text they refer to.
    last: HashMap<String, Report>,
    /// Whether the client asked for the findings of the whole workspace.
    whole: bool,
}

/// The answer to `kirigami/lintWorkspace`.
#[derive(Debug, Default, serde::Serialize)]
struct LintResult {
    files: usize,
    errors: usize,
    warnings: usize,
    infos: usize,
}

/// The request that checks every file of the workspace, not only the open
/// ones; the VS Code command "kirigami: Lint Workspace" sends it.
pub const LINT_WORKSPACE: &str = "kirigami/lintWorkspace";

impl<'c> Server<'c> {
    fn new(connection: &'c Connection, root: PathBuf) -> Server<'c> {
        Server {
            connection,
            config: Config::default_for(&root),
            root,
            workspace: Workspace::default(),
            open: HashMap::new(),
            last: HashMap::new(),
            whole: false,
        }
    }

    fn show(&self, typ: MessageType, message: String) {
        let params = ShowMessageParams { typ, message };
        self.notify(ShowMessage::METHOD, params);
    }

    fn notify(&self, method: &str, params: impl serde::Serialize) {
        // korsai-ignore[silent-error]: the LSP types always serialize
        let params = serde_json::to_value(params).unwrap_or_default();
        let _ = self
            .connection
            .sender
            .send(Message::Notification(Notification::new(
                method.into(),
                params,
            )));
    }

    /// Reads the configuration and all files of the workspace again and
    /// publishes the findings: of the whole workspace once the client asked
    /// for them, else of the open buffers.
    fn load(&mut self) {
        self.read();
        if self.whole {
            self.publish_all();
        } else {
            let paths: Vec<String> = self.open.keys().cloned().collect();
            for path in paths {
                self.publish(&path);
            }
        }
    }

    /// Reads the configuration and all files of the workspace; keeps the
    /// open buffers.
    fn read(&mut self) {
        self.config = match Config::resolve(&self.root, true, &self.root) {
            Ok(resolved) => {
                if let (Some(json), Some(toml)) = (&resolved.imported_from, &resolved.written) {
                    self.show(
                        MessageType::INFO,
                        format!(
                            "kirigami: no kirigami.toml found; imported {} into {}{}",
                            json.display(),
                            toml.display(),
                            if resolved.warnings.is_empty() {
                                String::new()
                            } else {
                                format!(
                                    " ({} settings not carried over, see the comments there)",
                                    resolved.warnings.len()
                                )
                            }
                        ),
                    );
                }
                if let Some(e) = &resolved.write_error {
                    self.show(MessageType::WARNING, format!("kirigami: {e}"));
                }
                resolved.config
            }
            Err(e) => {
                self.show(MessageType::ERROR, format!("kirigami: {e}"));
                Config::default_for(&self.root)
            }
        };
        let cache = kirigami_engine::deps::default_cache_dir();
        for w in kirigami_engine::deps::resolve(&mut self.config, &cache) {
            self.show(MessageType::WARNING, format!("kirigami: {w}"));
        }
        let open: Vec<(String, Vec<u8>)> = self
            .open
            .keys()
            .filter_map(|p| Some((p.clone(), self.workspace.get(p)?.bytes.clone())))
            .collect();
        let inputs = collect(&self.config, std::slice::from_ref(&self.root)).unwrap_or_else(|e| {
            self.show(MessageType::ERROR, format!("kirigami: {e}"));
            Vec::new()
        });
        self.workspace = Workspace::new(inputs);
        for (path, bytes) in open {
            self.set(&path, bytes);
        }
    }

    fn set(&mut self, path: &str, bytes: Vec<u8>) {
        let input = discover::input_for(&self.config, Path::new(path), bytes);
        self.workspace.update(input);
    }

    /// Checks `path` and publishes its diagnostics first, then checks the
    /// files of its abapGit object together (a class definition reports
    /// missing methods in its implementation part) and publishes the others.
    fn publish(&mut self, path: &str) {
        let excluded = discover::excluded(&self.config, Path::new(path));
        let own = vec![path.to_string()];
        let report = if excluded {
            Report::default()
        } else {
            self.workspace.check(&self.config, Some(&own))
        };
        self.send(&report, &own);
        let files = self.workspace.object_files(path);
        if files.len() > 1 && !excluded {
            let report = self.workspace.check(&self.config, Some(&files));
            let others: Vec<String> = files.into_iter().filter(|f| f != path).collect();
            // the file itself again only if the object changes its findings
            let key = |d: &kirigami_engine::Diagnostic| (d.rule, d.span, d.message.clone());
            let before: Vec<_> = self
                .last
                .get(path)
                .map(|r| r.diagnostics.iter().map(key).collect())
                .unwrap_or_default();
            let after: Vec<_> = report
                .diagnostics
                .iter()
                .filter(|d| report.files[d.file].path == path)
                .map(key)
                .collect();
            let changed = before != after;
            if changed {
                self.send(&report, &own);
            }
            self.send(&report, &others);
        }
    }

    /// Publishes the diagnostics of `files` from a report and keeps them for
    /// code actions. Linear in the report, also for the whole workspace.
    fn send(&mut self, report: &Report, files: &[String]) {
        let index: HashMap<&str, usize> = report
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.path.as_str(), i))
            .collect();
        let mut by_file: HashMap<usize, Vec<kirigami_engine::Diagnostic>> = HashMap::new();
        for d in &report.diagnostics {
            by_file.entry(d.file).or_default().push(d.clone());
        }
        for file in files {
            let mut own = Report::default();
            if let Some(&i) = index.get(file.as_str()) {
                own.files = vec![report.files[i].clone()];
                own.diagnostics = by_file.remove(&i).unwrap_or_default();
                for d in &mut own.diagnostics {
                    d.file = 0;
                }
            }
            let diagnostics = own.diagnostics.iter().map(diagnostic).collect();
            let uri = self
                .open
                .get(file)
                .cloned()
                .or_else(|| path_to_uri(Path::new(file)));
            if let Some(uri) = uri {
                self.notify(
                    PublishDiagnostics::METHOD,
                    PublishDiagnosticsParams {
                        uri,
                        diagnostics,
                        version: None,
                    },
                );
            }
            self.last.insert(file.clone(), own);
        }
    }

    /// Reads the workspace from disk again, checks every file of it and
    /// publishes all findings (`kirigami/lintWorkspace`). From then on a
    /// reload of the configuration checks the whole workspace again.
    fn lint_workspace(&mut self) -> LintResult {
        self.whole = true;
        self.read();
        self.publish_all()
    }

    /// Checks every file of the workspace and publishes its findings.
    fn publish_all(&mut self) -> LintResult {
        let report = self.workspace.check(&self.config, None);
        let (excluded, checked): (Vec<String>, Vec<String>) = report
            .files
            .iter()
            .map(|f| f.path.clone())
            .partition(|p| discover::excluded(&self.config, Path::new(p)));
        // an open buffer outside the excludes is in the workspace, too
        self.send(&Report::default(), &excluded);
        self.send(&report, &checked);
        let mut result = LintResult {
            files: checked.len(),
            ..LintResult::default()
        };
        let index: HashMap<&str, usize> = report
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.path.as_str(), i))
            .collect();
        let skip: std::collections::HashSet<usize> = excluded
            .iter()
            .filter_map(|p| index.get(p.as_str()).copied())
            .collect();
        for d in report
            .diagnostics
            .iter()
            .filter(|d| !skip.contains(&d.file))
        {
            match d.severity {
                Severity::Error => result.errors += 1,
                Severity::Warning => result.warnings += 1,
                _ => result.infos += 1,
            }
        }
        result
    }

    fn path_of(uri: &Uri) -> Option<String> {
        uri_to_path(uri).map(|p| discover::display(&p))
    }

    fn notification(&mut self, n: Notification) {
        match n.method.as_str() {
            DidOpenTextDocument::METHOD => {
                if let Ok(p) = cast_n::<DidOpenTextDocument>(n)
                    && let Some(path) = Self::path_of(&p.text_document.uri)
                {
                    self.open.insert(path.clone(), p.text_document.uri);
                    self.set(&path, p.text_document.text.into_bytes());
                    self.publish(&path);
                }
            }
            DidChangeTextDocument::METHOD => {
                if let Ok(p) = cast_n::<DidChangeTextDocument>(n)
                    && let Some(path) = Self::path_of(&p.text_document.uri)
                    && let Some(change) = p.content_changes.into_iter().last()
                {
                    self.set(&path, change.text.into_bytes());
                    self.publish(&path);
                }
            }
            DidCloseTextDocument::METHOD => {
                if let Ok(p) = cast_n::<DidCloseTextDocument>(n)
                    && let Some(path) = Self::path_of(&p.text_document.uri)
                {
                    self.open.remove(&path);
                    self.reload_file(&path);
                }
            }
            DidSaveTextDocument::METHOD => {}
            DidChangeWatchedFiles::METHOD => {
                if let Ok(p) = cast_n::<DidChangeWatchedFiles>(n) {
                    let paths: Vec<PathBuf> = p
                        .changes
                        .iter()
                        .filter_map(|c| uri_to_path(&c.uri))
                        .collect();
                    if paths.iter().any(|p| {
                        p.file_name().is_some_and(|n| {
                            n == kirigami_engine::CONFIG_FILE
                                || n == kirigami_engine::ABAPLINT_FILE
                                || n == ".gitignore"
                        })
                    }) {
                        self.load();
                        return;
                    }
                    for p in paths {
                        let path = discover::display(&p);
                        if !self.open.contains_key(&path) {
                            self.reload_file(&path);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Reads a file from disk again, or forgets it if it is gone, and
    /// publishes its diagnostics.
    fn reload_file(&mut self, path: &str) {
        let p = Path::new(path);
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        match std::fs::read(p) {
            Ok(bytes) if kirigami_engine::abapgit_name(name) => {
                self.set(path, bytes);
                self.publish(path);
            }
            _ => {
                self.workspace.remove(path);
                if let Some(uri) = path_to_uri(p) {
                    self.notify(
                        PublishDiagnostics::METHOD,
                        PublishDiagnosticsParams {
                            uri,
                            diagnostics: Vec::new(),
                            version: None,
                        },
                    );
                }
                self.last.remove(path);
            }
        }
    }

    fn request(&mut self, req: Request) {
        let id = req.id.clone();
        let result = match req.method.as_str() {
            CodeActionRequest::METHOD => match cast_r::<CodeActionRequest>(req) {
                Ok((_, params)) => serde_json::to_value(self.code_actions(params)).ok(),
                Err(_) => None,
            },
            LINT_WORKSPACE => serde_json::to_value(self.lint_workspace()).ok(),
            _ => {
                let _ = self
                    .connection
                    .sender
                    .send(Message::Response(Response::new_err(
                        id,
                        lsp_server::ErrorCode::MethodNotFound as i32,
                        format!("unknown request {}", req.method),
                    )));
                return;
            }
        };
        self.respond(id, result.unwrap_or(serde_json::Value::Null));
    }

    fn respond(&self, id: RequestId, result: serde_json::Value) {
        let _ = self
            .connection
            .sender
            .send(Message::Response(Response::new_ok(id, result)));
    }

    fn code_actions(&self, params: CodeActionParams) -> Vec<CodeActionOrCommand> {
        let uri = params.text_document.uri;
        let Some(path) = Self::path_of(&uri) else {
            return Vec::new();
        };
        let only = params.context.only.unwrap_or_default();
        let wants = |kind: &str| {
            only.is_empty()
                || only
                    .iter()
                    .any(|k| kind == k.as_str() || kind.starts_with(&format!("{}.", k.as_str())))
        };
        let mut actions = Vec::new();
        let Some(report) = self.last.get(&path) else {
            return actions;
        };
        let Some(file) = report.files.first() else {
            return actions;
        };
        let lines = LineIndex::new(&file.text);
        if wants(CodeActionKind::QUICKFIX.as_str()) {
            for d in &report.diagnostics {
                let Some(f) = &d.fix else { continue };
                let range = range(&d.start, &d.end);
                if !overlaps(&range, &params.range) {
                    continue;
                }
                let edits = f
                    .edits
                    .iter()
                    .map(|e| TextEdit {
                        range: range_of(&lines, e.span.start, e.span.end),
                        new_text: e.replacement.clone(),
                    })
                    .collect();
                actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("{} ({})", f.title, d.rule),
                    kind: Some(CodeActionKind::QUICKFIX),
                    diagnostics: Some(vec![diagnostic(d)]),
                    edit: Some(edit(&uri, edits)),
                    is_preferred: Some(f.safe),
                    ..CodeAction::default()
                }));
            }
        }
        if wants(FIX_ALL)
            && report
                .diagnostics
                .iter()
                .any(|d| d.fix.as_ref().is_some_and(|f| f.safe))
            && let Some(input) = self.workspace.get(&path)
        {
            let outcome = fix(&self.config, vec![input.clone()]);
            if let Some(fixed) = outcome.files.first() {
                let new_text = String::from_utf8_lossy(&fixed.fixed).into_owned();
                let old = String::from_utf8_lossy(&input.bytes);
                let end = end_of(&old);
                actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("Fix all safe kirigami findings ({})", fixed.applied),
                    kind: Some(CodeActionKind::new(FIX_ALL)),
                    edit: Some(edit(
                        &uri,
                        vec![TextEdit {
                            range: Range::new(Position::new(0, 0), end),
                            new_text,
                        }],
                    )),
                    ..CodeAction::default()
                }));
            }
        }
        actions
    }
}

fn edit(uri: &Uri, edits: Vec<TextEdit>) -> WorkspaceEdit {
    WorkspaceEdit {
        changes: Some(std::collections::HashMap::from([(uri.clone(), edits)])),
        ..WorkspaceEdit::default()
    }
}

/// The end of a text as an LSP position (UTF-16 columns).
fn end_of(text: &str) -> Position {
    let line = text.split('\n').count().saturating_sub(1);
    let last = text.rsplit('\n').next().unwrap_or("");
    Position::new(line as u32, last.encode_utf16().count() as u32)
}

fn overlaps(a: &Range, b: &Range) -> bool {
    let key = |p: &Position| (p.line, p.character);
    key(&a.start) <= key(&b.end) && key(&b.start) <= key(&a.end)
}

fn position(p: &SrcPosition) -> Position {
    Position::new(p.line.saturating_sub(1), p.column.saturating_sub(1))
}

fn range(start: &SrcPosition, end: &SrcPosition) -> Range {
    Range::new(position(start), position(end))
}

fn range_of(lines: &LineIndex<'_>, start: u32, end: u32) -> Range {
    range(&lines.position(start), &lines.position(end))
}

fn diagnostic(d: &kirigami_engine::Diagnostic) -> Diagnostic {
    Diagnostic {
        range: range(&d.start, &d.end),
        severity: Some(match d.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
            Severity::Info => DiagnosticSeverity::INFORMATION,
        }),
        code: Some(NumberOrString::String(d.rule.to_string())),
        source: Some("kirigami".into()),
        message: d.message.clone(),
        ..Diagnostic::default()
    }
}

fn cast_n<N: lsp_types::notification::Notification>(
    n: Notification,
) -> Result<N::Params, ExtractError<Notification>> {
    n.extract(N::METHOD)
}

fn cast_r<R: lsp_types::request::Request>(
    req: Request,
) -> Result<(RequestId, R::Params), ExtractError<Request>> {
    req.extract(R::METHOD)
}
