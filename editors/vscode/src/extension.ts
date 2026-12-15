// The kirigami extension: starts `kirigami --lsp` and hands diagnostics and
// code actions to VS Code (FR-35).
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import {
  LanguageClient,
  type LanguageClientOptions,
  type ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;
let output: vscode.LogOutputChannel | undefined;

/** The binary: the setting, else the one in the VSIX, else `kirigami` from PATH. */
export function serverCommand(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace.getConfiguration("kirigami").get<string>("path", "").trim();
  if (configured) {
    return configured;
  }
  const exe = process.platform === "win32" ? "kirigami.exe" : "kirigami";
  const bundled = context.asAbsolutePath(path.join("bin", exe));
  return fs.existsSync(bundled) ? bundled : "kirigami";
}

async function start(context: vscode.ExtensionContext): Promise<void> {
  output ??= vscode.window.createOutputChannel("kirigami", { log: true });
  const command = serverCommand(context);
  const serverOptions: ServerOptions = {
    command,
    // No `transport`: the client then talks stdio without appending
    // `--stdio`, so older binaries set in "kirigami.path" start too.
    args: ["--lsp"],
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "abap" },
      { scheme: "file", language: "abap-cds" },
      { scheme: "file", pattern: "**/*.{abap,asddls,asddlxs,asdcls,asbdef,srvdsrv,xml}" },
    ],
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher(
        "**/{kirigami.toml,.gitignore,*.abap,*.asddls,*.asddlxs,*.asdcls,*.asbdef,*.srvdsrv,*.xml}",
      ),
    },
    outputChannel: output,
  };
  client = new LanguageClient("kirigami", "kirigami", serverOptions, clientOptions);
  try {
    await client.start();
  } catch (error) {
    void vscode.window.showErrorMessage(
      `kirigami: cannot start \`${command} --lsp\` (${String(error)}). Set "kirigami.path" or install kirigami.`,
    );
  }
}

async function stop(): Promise<void> {
  const running = client;
  client = undefined;
  if (running) {
    await running.stop();
  }
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  context.subscriptions.push(
    vscode.commands.registerCommand("kirigami.restartServer", async () => {
      await stop();
      await start(context);
    }),
    vscode.commands.registerCommand("kirigami.showOutput", () => output?.show()),
    vscode.workspace.onDidChangeConfiguration(async (e) => {
      if (e.affectsConfiguration("kirigami.path")) {
        await stop();
        await start(context);
      }
    }),
  );
  await start(context);
}

export async function deactivate(): Promise<void> {
  await stop();
}
