// Which binary the extension starts (FR-35).
import * as assert from "node:assert/strict";
import * as path from "node:path";
import { test } from "node:test";
import { resolveBinary } from "../src/binary";

const ext = path.join("/ext", "kirigami");

test("the setting wins, trimmed", () => {
  assert.deepEqual(resolveBinary("  /opt/kirigami  ", ext, "linux", () => true), {
    command: "/opt/kirigami",
    source: "setting",
  });
});

test("the bundled binary comes next", () => {
  const bundled = path.join(ext, "bin", "kirigami");
  assert.deepEqual(resolveBinary("", ext, "linux", (f) => f === bundled), {
    command: bundled,
    source: "bundled",
  });
});

test("on Windows the bundled binary is kirigami.exe", () => {
  const bundled = path.join(ext, "bin", "kirigami.exe");
  assert.deepEqual(resolveBinary("", ext, "win32", (f) => f === bundled), {
    command: bundled,
    source: "bundled",
  });
});

test("without a setting or bundled binary, kirigami from PATH", () => {
  assert.deepEqual(resolveBinary(" ", ext, "darwin", () => false), { command: "kirigami", source: "path" });
});
