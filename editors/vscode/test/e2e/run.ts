// Starts a downloaded VS Code with this extension and a temporary workspace,
// then runs test/e2e/suite.ts inside the extension host. The extension
// starts the real language server from bin/ (FR-35).

import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import { runTests } from "@vscode/test-electron";

async function main(): Promise<void> {
  const root = path.resolve(__dirname, "../../..");
  const exe = process.platform === "win32" ? "kirigami.exe" : "kirigami";
  if (!fs.existsSync(path.join(root, "bin", exe))) {
    throw new Error(`bin/${exe} is missing: copy the kirigami binary of this commit there first`);
  }
  const workspace = fs.mkdtempSync(path.join(os.tmpdir(), "kirigami-e2e-"));
  // workspaceContains activation is evaluated at startup, as in a real
  // abapGit repository.
  // the test texts use CRLF line breaks, which line_break_style would report,
  // and statements before any event, which implicit_start_of_selection would
  fs.writeFileSync(
    path.join(workspace, "kirigami.toml"),
    'extends = "all"\n' +
      "[rules.line_break_style]\nenabled = false\n" +
      "[rules.implicit_start_of_selection]\nenabled = false\n",
  );
  fs.writeFileSync(path.join(workspace, "zseed.prog.abap"), "REPORT zseed.\r\n");
  try {
    await runTests({
      extensionDevelopmentPath: root,
      extensionTestsPath: path.resolve(__dirname, "suite.js"),
      launchArgs: [workspace, "--disable-extensions", "--disable-workspace-trust"],
      extensionTestsEnv: { KIRIGAMI_E2E_WORKSPACE: workspace },
    });
  } finally {
    fs.rmSync(workspace, { recursive: true, force: true });
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
