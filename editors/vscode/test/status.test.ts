// The status bar item's text and hover.
import * as assert from "node:assert/strict";
import { test } from "node:test";
import { describeCounts, profileOf, type StatusInfo, statusText, statusTooltip } from "../src/status";

const none = { errors: 0, warnings: 0, infos: 0 };

function info(over: Partial<StatusInfo> = {}): StatusInfo {
  return {
    state: "running",
    version: "0.2.0",
    command: "/ext/bin/kirigami",
    source: "bundled",
    profile: "recommended",
    workspace: { files: 0, counts: none },
    ...over,
  };
}

test("text follows the server state", () => {
  assert.equal(statusText(info({ state: "starting" })), "$(sync~spin) kirigami");
  assert.equal(statusText(info({ state: "failed" })), "$(error) kirigami");
  assert.equal(statusText(info({ state: "stopped" })), "$(circle-slash) kirigami");
  assert.equal(statusText(info()), "$(kirigami-logo) kirigami");
});

test("text counts the active file's findings by their worst severity", () => {
  const file = (counts: typeof none) => info({ file: { name: "z.prog.abap", counts } });
  assert.equal(statusText(file(none)), "$(kirigami-logo) kirigami");
  assert.equal(statusText(file({ errors: 0, warnings: 0, infos: 2 })), "$(kirigami-logo) kirigami $(info) 2");
  assert.equal(statusText(file({ errors: 0, warnings: 3, infos: 1 })), "$(kirigami-logo) kirigami $(warning) 4");
  assert.equal(statusText(file({ errors: 1, warnings: 3, infos: 0 })), "$(kirigami-logo) kirigami $(error) 4");
});

test("counts read as words", () => {
  assert.equal(describeCounts(none), "no findings");
  assert.equal(describeCounts({ errors: 1, warnings: 2, infos: 0 }), "1 error, 2 warnings");
  assert.equal(describeCounts({ errors: 0, warnings: 0, infos: 1 }), "1 info");
});

test("the hover shows version, file, workspace, configuration and binary", () => {
  const hover = statusTooltip(
    info({
      config: "kirigami.toml",
      profile: "clean",
      file: { name: "zcl_a.clas.abap", counts: { errors: 0, warnings: 2, infos: 0 } },
      workspace: { files: 3, counts: { errors: 1, warnings: 4, infos: 0 } },
    }),
  );
  assert.match(hover, /\*\*kirigami\*\* 0\\\.2\\\.0 · \$\(pass\) running/);
  assert.match(hover, /`zcl_a\.clas\.abap`: 2 warnings/);
  assert.match(hover, /Checked files: 1 error, 4 warnings in 3 files/);
  assert.match(hover, /`kirigami\.toml`, profile `clean` · \[Open\]\(command:kirigami\.openConfig\)/);
  assert.match(hover, /`\/ext\/bin\/kirigami` \(shipped with the extension\)/);
  assert.match(hover, /\(command:kirigami\.restartServer\)/);
  assert.match(hover, /\(command:kirigami\.showOutput\)/);
  assert.match(hover, /\[Show problems\]\(command:kirigami\.showProblems\)/);
  assert.match(hover, /Lint workspace\]\(command:kirigami\.lintWorkspace\)/);
});

test("the hover of a failed server shows why and no version", () => {
  const hover = statusTooltip(
    info({ state: "failed", version: undefined, source: "setting", error: "cannot start /nope --lsp: spawn ENOENT" }),
  );
  assert.match(hover, /^\*\*kirigami\*\* · \$\(error\) not running/);
  assert.match(hover, /cannot start \/nope \\-\\-lsp: spawn ENOENT/);
  assert.match(hover, /from the kirigami\.path setting/);
  assert.match(hover, /No kirigami\.toml, profile `recommended`/);
});

test("an error message cannot inject a command link", () => {
  const hover = statusTooltip(info({ state: "failed", error: "[x](command:workbench.action.quit)" }));
  assert.doesNotMatch(hover, /\]\(command:workbench/);
});

test("a path with a backtick stays inline code", () => {
  assert.match(statusTooltip(info({ command: "/a`b/kirigami" })), /`` \/a`b\/kirigami ``/);
});

test("profile comes from extends", () => {
  assert.equal(profileOf(undefined), "recommended");
  assert.equal(profileOf('# x\nextends = "clean"\n'), "clean");
  assert.equal(profileOf("extends='all'"), "all");
  assert.equal(profileOf("[rules]\nline_length = 120\n"), "recommended");
});
