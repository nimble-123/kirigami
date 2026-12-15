// Fills the views the page shows without scripting, in site/dist/index.html,
// from kirigami.wasm and render.js, the same code the page runs: the hero,
// the rule catalog, the outputs and the fix diff. Run by site/build.sh:
//   node site/fill.mjs site/dist
// Each view sits between <!-- fill:name --> and <!-- /fill --> markers.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { rows, pretty, diffRows, ruleRows, plural } from "./render.js";

const dist = process.argv[2] ?? "site/dist";
const keywords = readFileSync(join(dist, "keywords.js"), "utf8");
// keywords.js sets self.KEYWORDS for the page; here the same for render.js
globalThis.self = globalThis;
new Function(keywords)();

const { instance } = await WebAssembly.instantiate(readFileSync(join(dist, "kirigami.wasm")), {});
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
const PROFILES = { recommended: 0, clean: 1, all: 2 };
const lint = (name, profile, fix = false) => {
  const source = readFileSync(join(dist, "samples", name), "utf8");
  return { source, r: take(w.lint(...put(name), ...put(source), PROFILES[profile], fix ? 1 : 0)) };
};

const views = {};

// hero: the class with profile clean, the tab selected in index.html
const hero = lint("zcl_flight_check.clas.abap", "clean");
views["hero-code"] = rows(hero.source, "abap", hero.r.diagnostics);
views["hero-cmd"] = "kirigami zcl_flight_check.clas.abap";
views["hero-out"] = `<span class="dim"># kirigami.toml: extends = "clean"</span>\n${pretty(hero.r.outputs.pretty.trimEnd())}`;
views["hero-status"] = `${plural(hero.r.diagnostics.length, "finding")} with clean, ${hero.r.rules} rules`;

// rules
const { rules } = take(w.rules());
views["rule-rows"] = ruleRows(rules);
for (const p of Object.keys(PROFILES)) views[`count-${p}`] = String(rules.filter((r) => r.profiles.includes(p)).length);

// outputs and the fix diff: the legacy report with profile clean
const out = lint("zr_legacy_report.prog.abap", "clean");
views["out-pretty"] = pretty(out.r.outputs.pretty.trimEnd());
const fixed = lint("zr_legacy_report.prog.abap", "clean", true);
views["fix-diff"] = diffRows(fixed.source, fixed.r.fixed ?? fixed.source, "abap");
views["fix-applied"] = String(fixed.r.applied);
const left = fixed.r.diagnostics.length;
views["fix-left"] = `${plural(left, "finding")} left`;

const file = join(dist, "index.html");
let html = readFileSync(file, "utf8");
let filled = 0;
html = html.replace(/<!-- fill:([\w-]+) -->[\s\S]*?<!-- \/fill -->/g, (all, name) => {
  if (!(name in views)) throw new Error(`fill.mjs: no view named ${name}`);
  filled++;
  return views[name];
});
writeFileSync(file, html);
console.log(`fill.mjs: ${filled} views filled from kirigami.wasm`);
