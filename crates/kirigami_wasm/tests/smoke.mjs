// The C ABI of kirigami.wasm, called from Node the way the website's worker
// (site/worker.js) calls it: alloc, lint, result_len, dealloc and rules.
// Run by CI after site/build.sh:
//   node crates/kirigami_wasm/tests/smoke.mjs site/dist/kirigami.wasm
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]), {});
const w = instance.exports;
const put = (text) => {
  const bytes = new TextEncoder().encode(text);
  const ptr = w.alloc(bytes.length);
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  return [ptr, bytes.length];
};
const take = (res) => {
  const len = w.result_len();
  const json = new TextDecoder().decode(new Uint8Array(w.memory.buffer, res, len).slice());
  w.dealloc(res, len);
  return JSON.parse(json);
};
const lint = (name, source, profile, fix) => take(w.lint(...put(name), ...put(source), profile, fix));

const src = "REPORT zsmoke.\nDATA lv TYPE i.\nIF lv EQ 1.\n  MOVE 2 TO lv.\nENDIF.\n";
const rec = lint("zsmoke.prog.abap", src, 0, 0);
assert.equal(rec.profile, "recommended");
assert.deepEqual(rec.diagnostics.map((d) => d.rule), ["obsolete_statement"]);
assert.equal(rec.diagnostics[0].line, 4);
assert.equal(rec.diagnostics[0].column, 3);
for (const f of ["pretty", "compact", "json", "sarif"]) assert.equal(typeof rec.outputs[f], "string");
JSON.parse(rec.outputs.sarif);

const clean = lint("zsmoke.prog.abap", src, 1, 0);
assert.ok(clean.diagnostics.some((d) => d.rule === "preferred_compare_operator"));

const fixed = lint("zsmoke.prog.abap", src, 1, 1);
assert.equal(fixed.applied, 2);
assert.equal(fixed.fixed, "REPORT zsmoke.\nDATA lv TYPE i.\nIF lv = 1.\n  lv = 2.\nENDIF.\n");
assert.equal(fixed.diagnostics.length, 0);

const broken = lint("zsmoke.prog.abap", "DATA foo TYPE.\n", 2, 0);
assert.equal(broken.diagnostics[0].rule, "parser_error");

// many calls: no leak that grows memory without bound
const before = w.memory.buffer.byteLength;
for (let i = 0; i < 500; i++) lint("zsmoke.prog.abap", src, 2, i % 2);
assert.ok(w.memory.buffer.byteLength <= before * 2, "memory grows with every call");

const { rules } = take(w.rules());
assert.ok(rules.length > 0 && rules.every((r) => r.id && r.profiles.includes("all")));
console.log(`kirigami.wasm: ${rules.length} rules, C ABI ok`);
