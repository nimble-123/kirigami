// End-to-end tests inside a real VS Code: the extension starts the bundled
// kirigami binary as language server, shows its findings and quick fixes,
// and reports the server's state in the status bar.

import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import type { StatusInfo } from "../../src/status";
import { statusText, statusTooltip } from "../../src/status";

type Test = [name: string, body: () => Promise<void>];

interface KirigamiApi {
  status(): StatusInfo;
}

// A program whose REPORT name matches its file (main_file_contents), so
// its only possible finding is the obsolete MOVE.
function program(name: string, statement: string): string {
  return `REPORT ${name}.\r\nDATA a TYPE i.\r\nDATA b TYPE i.\r\n${statement}\r\n`;
}
const OBSOLETE = (name: string) => program(name, "MOVE a TO b.");
const CLEAN = (name: string) => program(name, "b = a.");

let api: KirigamiApi;

async function waitFor<T>(get: () => T | undefined, what: string, ms = 20000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = get();
    if (v !== undefined) {
      return v;
    }
    if (Date.now() > end) {
      throw new Error(`timed out waiting for ${what}; status: ${JSON.stringify(api?.status())}`);
    }
    await new Promise((r) => setTimeout(r, 50));
  }
}

function running(): Promise<StatusInfo> {
  return waitFor(() => {
    const s = api.status();
    return s.state === "running" ? s : undefined;
  }, "a running server");
}

async function openFile(name: string, text: string): Promise<vscode.TextDocument> {
  const dir = process.env.KIRIGAMI_E2E_WORKSPACE;
  assert.ok(dir, "KIRIGAMI_E2E_WORKSPACE not set");
  const file = path.join(dir, name);
  fs.writeFileSync(file, text);
  const doc = await vscode.workspace.openTextDocument(file);
  await vscode.window.showTextDocument(doc);
  return doc;
}

function kirigamiDiagnostics(doc: vscode.TextDocument): vscode.Diagnostic[] {
  return vscode.languages.getDiagnostics(doc.uri).filter((d) => d.source === "kirigami");
}

const tests: Test[] = [
  [
    "activates in an abapGit-style workspace and starts the bundled server",
    async () => {
      const ext = vscode.extensions.all.find((e) => e.packageJSON.name === "kirigami");
      assert.ok(ext, "extension not installed");
      api = await waitFor(() => (ext.isActive ? (ext.exports as KirigamiApi) : undefined), "activation");
      const status = await running();
      assert.equal(status.source, "bundled");
      assert.equal(path.basename(path.dirname(status.command)), "bin");
      // the binary of this commit: same version as the extension
      assert.equal(status.version, ext.packageJSON.version);
    },
  ],
  [
    "reports a finding with the server's rule and a quick fix",
    async () => {
      const doc = await openFile("z_obsolete.prog.abap", OBSOLETE("z_obsolete"));
      const diags = await waitFor(() => {
        const d = kirigamiDiagnostics(doc);
        return d.length > 0 ? d : undefined;
      }, "diagnostics");
      assert.equal(diags.length, 1, JSON.stringify(diags.map((d) => String(d.code))));
      assert.equal(String(diags[0].code), "obsolete_statement");
      assert.equal(diags[0].range.start.line, 3);
      const actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
        "vscode.executeCodeActionProvider",
        doc.uri,
        diags[0].range,
      );
      const fix = actions.find((a) => a.kind?.value === "quickfix");
      assert.ok(fix?.edit, `no quick fix in ${JSON.stringify(actions.map((a) => a.title))}`);
      assert.ok(await vscode.workspace.applyEdit(fix.edit));
      assert.equal(doc.getText(), CLEAN("z_obsolete"));
      await waitFor(() => (kirigamiDiagnostics(doc).length === 0 ? true : undefined), "the finding to go");
    },
  ],
  [
    "status bar counts the active file's findings",
    async () => {
      await openFile("z_status.prog.abap", OBSOLETE("z_status"));
      const status = await waitFor(() => {
        const s = api.status();
        return s.file?.name === "z_status.prog.abap" && s.file.counts.warnings + s.file.counts.errors + s.file.counts.infos > 0
          ? s
          : undefined;
      }, "the file's findings in the status");
      assert.match(statusText(status), /^\$\(kirigami-logo\) kirigami \$\((error|warning|info)\) 1$/);
      assert.ok(status.workspace.files >= 1);
      assert.equal(status.config, "kirigami.toml");
      assert.equal(status.profile, "all");
      const hover = statusTooltip(status);
      assert.match(hover, /`z_status\.prog\.abap`: 1 /);
      assert.match(hover, /profile `all`/);
    },
  ],
  [
    "status bar shows a clean file as clean",
    async () => {
      await openFile("z_clean.prog.abap", CLEAN("z_clean"));
      await waitFor(() => (api.status().file?.name === "z_clean.prog.abap" ? true : undefined), "the clean file");
      // give the server a moment to publish (no findings: nothing changes)
      await new Promise((r) => setTimeout(r, 500));
      assert.equal(statusText(api.status()), "$(kirigami-logo) kirigami");
    },
  ],
  [
    "the logo icon ships with the extension",
    async () => {
      const ext = vscode.extensions.all.find((e) => e.packageJSON.name === "kirigami");
      assert.ok(ext);
      const icon = ext.packageJSON.contributes.icons["kirigami-logo"].default;
      assert.ok(fs.existsSync(path.join(ext.extensionPath, icon.fontPath)), icon.fontPath);
      // the status item's click target
      await vscode.commands.executeCommand("kirigami.showProblems");
    },
  ],
  [
    "Lint Workspace reports files that are not open",
    async () => {
      const dir = process.env.KIRIGAMI_E2E_WORKSPACE ?? "";
      const file = path.join(dir, "z_unopened.prog.abap");
      fs.writeFileSync(file, OBSOLETE("z_unopened"));
      const uri = vscode.Uri.file(file);
      const result = await vscode.commands.executeCommand<{ files: number; warnings: number }>(
        "kirigami.lintWorkspace",
      );
      assert.ok(result, "no result");
      assert.ok(result.files >= 3, JSON.stringify(result));
      const findings = await waitFor(() => {
        const d = vscode.languages.getDiagnostics(uri).filter((x) => x.source === "kirigami");
        return d.length > 0 ? d : undefined;
      }, "findings of the unopened file");
      assert.equal(findings.length, 1);
    },
  ],
  [
    "Restart Server starts the server again",
    async () => {
      await vscode.commands.executeCommand("kirigami.restartServer");
      const status = await running();
      assert.ok(status.version);
    },
  ],
  [
    "a wrong kirigami.path shows a failed server, fixing it recovers",
    async () => {
      const config = vscode.workspace.getConfiguration("kirigami");
      const missing = path.join(process.env.KIRIGAMI_E2E_WORKSPACE ?? "", "no-such-kirigami");
      await config.update("path", missing, vscode.ConfigurationTarget.Workspace);
      try {
        const failed = await waitFor(() => {
          const s = api.status();
          return s.state === "failed" ? s : undefined;
        }, "a failed server");
        assert.equal(failed.source, "setting");
        assert.equal(failed.command, missing);
        assert.equal(statusText(failed), "$(error) kirigami");
        assert.match(statusTooltip(failed), /not running/);
      } finally {
        await config.update("path", undefined, vscode.ConfigurationTarget.Workspace);
      }
      const status = await running();
      assert.equal(status.source, "bundled");
    },
  ],
];

// Entry point called by the VS Code test host.
export async function run(): Promise<void> {
  let failed = 0;
  for (const [name, body] of tests) {
    try {
      await body();
      console.log(`ok   ${name}`);
    } catch (e) {
      failed += 1;
      console.log(`FAIL ${name}\n${e instanceof Error ? e.stack : String(e)}`);
    }
  }
  console.log(`e2e: ${tests.length - failed} passed, ${failed} failed`);
  if (failed > 0) {
    throw new Error(`${failed} e2e test(s) failed`);
  }
}
