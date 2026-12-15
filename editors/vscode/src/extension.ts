// The kirigami extension: starts `kirigami --lsp`, hands diagnostics and
// code actions to VS Code (FR-35) and shows the server's state in the
// status bar.
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import {
  LanguageClient,
  type LanguageClientOptions,
  type ServerOptions,
  State,
} from "vscode-languageclient/node";
import { resolveBinary, type ServerBinary } from "./binary";
import {
  type Counts,
  HOVER_COMMANDS,
  profileOf,
  type ServerState,
  type StatusInfo,
  statusText,
  statusTooltip,
} from "./status";

/** What the extension returns from `activate`; the end-to-end tests read it. */
export interface KirigamiApi {
  status(): StatusInfo;
}

// Plain filters: both VS Code and the language client accept them.
const SELECTOR: { scheme: string; language?: string; pattern?: string }[] = [
  { scheme: "file", language: "abap" },
  { scheme: "file", language: "abap-cds" },
  { scheme: "file", pattern: "**/*.{abap,asddls,asddlxs,asdcls,asbdef,srvdsrv,xml}" },
];

let client: LanguageClient | undefined;
let output: vscode.LogOutputChannel | undefined;
let item: vscode.StatusBarItem | undefined;
let binary: ServerBinary = { command: "kirigami", source: "path" };
let state: ServerState = "stopped";
let failure: string | undefined;

/** The binary: the setting, else the one in the VSIX, else `kirigami` from PATH. */
export function serverBinary(context: vscode.ExtensionContext): ServerBinary {
  const configured = vscode.workspace.getConfiguration("kirigami").get<string>("path", "");
  return resolveBinary(configured, context.extensionPath, process.platform, fs.existsSync);
}

/** The kirigami.toml the server finds: in the root folder or above it. */
function configFile(): string | undefined {
  const root = vscode.workspace.workspaceFolders?.[0]?.uri;
  if (root?.scheme !== "file") {
    return undefined;
  }
  for (let dir = root.fsPath; ; dir = path.dirname(dir)) {
    const file = path.join(dir, "kirigami.toml");
    if (fs.existsSync(file)) {
      return file;
    }
    if (path.dirname(dir) === dir) {
      return undefined;
    }
  }
}

function count(diagnostics: readonly vscode.Diagnostic[], into: Counts): number {
  let n = 0;
  for (const d of diagnostics) {
    if (d.source !== "kirigami") {
      continue;
    }
    n += 1;
    if (d.severity === vscode.DiagnosticSeverity.Error) into.errors += 1;
    else if (d.severity === vscode.DiagnosticSeverity.Warning) into.warnings += 1;
    else into.infos += 1;
  }
  return n;
}

function currentStatus(): StatusInfo {
  const config = configFile();
  let toml: string | undefined;
  try {
    toml = config ? fs.readFileSync(config, "utf8") : undefined;
  } catch {
    toml = undefined;
  }
  const workspace = { files: 0, counts: { errors: 0, warnings: 0, infos: 0 } };
  for (const [, diagnostics] of vscode.languages.getDiagnostics()) {
    if (count(diagnostics, workspace.counts) > 0) {
      workspace.files += 1;
    }
  }
  let file: StatusInfo["file"];
  const doc = vscode.window.activeTextEditor?.document;
  if (doc && vscode.languages.match(SELECTOR, doc) > 0) {
    const counts = { errors: 0, warnings: 0, infos: 0 };
    count(vscode.languages.getDiagnostics(doc.uri), counts);
    file = { name: path.basename(doc.uri.fsPath), counts };
  }
  return {
    state,
    version: state === "running" ? client?.initializeResult?.serverInfo?.version : undefined,
    command: binary.command,
    source: binary.source,
    error: failure,
    config: config ? vscode.workspace.asRelativePath(config) : undefined,
    profile: profileOf(toml),
    file,
    workspace,
  };
}

function render(): void {
  if (!item) {
    return;
  }
  const info = currentStatus();
  item.text = statusText(info);
  const tooltip = new vscode.MarkdownString(statusTooltip(info), true);
  tooltip.isTrusted = { enabledCommands: HOVER_COMMANDS };
  item.tooltip = tooltip;
  item.backgroundColor =
    info.state === "failed" ? new vscode.ThemeColor("statusBarItem.errorBackground") : undefined;
}

function setState(next: ServerState, error?: string): void {
  state = next;
  failure = error;
  render();
}

async function start(context: vscode.ExtensionContext): Promise<void> {
  output ??= vscode.window.createOutputChannel("kirigami", { log: true });
  binary = serverBinary(context);
  const serverOptions: ServerOptions = {
    command: binary.command,
    // No `transport`: the client then talks stdio without appending
    // `--stdio`, so older binaries set in "kirigami.path" start too.
    args: ["--lsp"],
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: SELECTOR,
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher(
        "**/{kirigami.toml,.gitignore,*.abap,*.asddls,*.asddlxs,*.asdcls,*.asbdef,*.srvdsrv,*.xml}",
      ),
    },
    outputChannel: output,
  };
  const created = new LanguageClient("kirigami", "kirigami", serverOptions, clientOptions);
  client = created;
  created.onDidChangeState((e) => {
    if (client !== created) {
      return;
    }
    if (e.newState === State.Running) setState("running");
    else if (e.newState === State.Starting) setState("starting");
    else if (state !== "failed") setState("stopped", failure);
  });
  setState("starting");
  try {
    await created.start();
    if (client === created) {
      setState("running");
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (client === created) {
      setState("failed", `cannot start ${binary.command} --lsp: ${message}`);
    }
    void vscode.window.showErrorMessage(
      `kirigami: cannot start \`${binary.command} --lsp\` (${message}). Set "kirigami.path" or install kirigami.`,
    );
  }
}

async function stop(): Promise<void> {
  const running = client;
  client = undefined;
  setState("stopped");
  if (running?.isRunning()) {
    // A server that already exited makes stop() fail (EPIPE on the
    // shutdown request); the caller must still be able to start a new one.
    await running.stop().catch(() => running.dispose().catch(() => undefined));
  } else {
    await running?.dispose().catch(() => undefined);
  }
}

export async function activate(context: vscode.ExtensionContext): Promise<KirigamiApi> {
  item = vscode.window.createStatusBarItem("kirigami.status", vscode.StatusBarAlignment.Right, 100);
  item.name = "kirigami";
  item.command = "kirigami.showOutput";
  item.show();
  context.subscriptions.push(
    item,
    vscode.commands.registerCommand("kirigami.restartServer", async () => {
      await stop();
      await start(context);
    }),
    vscode.commands.registerCommand("kirigami.showOutput", () => output?.show()),
    vscode.commands.registerCommand("kirigami.openConfig", async () => {
      const file = configFile();
      if (file) {
        await vscode.window.showTextDocument(vscode.Uri.file(file));
      }
    }),
    vscode.workspace.onDidChangeConfiguration(async (e) => {
      if (e.affectsConfiguration("kirigami.path")) {
        await stop();
        await start(context);
      }
    }),
    vscode.languages.onDidChangeDiagnostics(render),
    vscode.window.onDidChangeActiveTextEditor(render),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (path.basename(doc.uri.fsPath) === "kirigami.toml") render();
    }),
  );
  await start(context);
  return { status: currentStatus };
}

export async function deactivate(): Promise<void> {
  await stop();
}
