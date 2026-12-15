// kirigami website: the hero, the rule catalog, the outputs, the fix diff,
// the playground and the speed measurement, all from kirigami.wasm in a Web
// Worker (worker.js). Without scripting, the views that fill.mjs filled in
// at build time stay as they are.

import { esc, rows, pretty, compact, json, diffRows, highlight, langOf, plural } from "./render.js";

const $ = (id) => document.getElementById(id);
const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;

// ---- the worker ---------------------------------------------------------------

const TIMEOUT_MS = 8000;
const engine = {
  worker: null,
  ready: null,
  next: 1,
  pending: new Map(),
  failed: false,
};

function startWorker() {
  engine.worker = new Worker("worker.js");
  engine.ready = new Promise((resolve) => {
    engine.worker.onmessage = ({ data: m }) => {
      if (m.type === "ready") return resolve(true);
      if (m.type === "load-error") {
        engine.failed = true;
        resolve(false);
        for (const p of engine.pending.values()) p.reject(new Error("load"));
        engine.pending.clear();
        return;
      }
      const p = engine.pending.get(m.id);
      if (!p) return;
      engine.pending.delete(m.id);
      clearTimeout(p.timer);
      if (m.type === "panic") {
        restartWorker();
        p.reject(new Error("panic"));
      } else p.resolve(m.result);
    };
  });
}

function restartWorker() {
  engine.worker.terminate();
  for (const p of engine.pending.values()) {
    clearTimeout(p.timer);
    p.reject(new Error("restart"));
  }
  engine.pending.clear();
  startWorker();
}

/** Sends a request to kirigami.wasm; rejects on a panic or a timeout. */
async function ask(msg) {
  if (!engine.worker) startWorker();
  if (!(await engine.ready)) throw new Error("load");
  const id = engine.next++;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      engine.pending.delete(id);
      restartWorker();
      reject(new Error("timeout"));
    }, TIMEOUT_MS);
    engine.pending.set(id, { resolve, reject, timer });
    engine.worker.postMessage({ ...msg, id });
  });
}

const samples = new Map();
async function sample(file) {
  if (!samples.has(file)) samples.set(file, fetch(`samples/${file}`).then((r) => (r.ok ? r.text() : Promise.reject(new Error(file)))));
  return samples.get(file);
}

const counts = (r) => {
  const e = r.diagnostics.filter((d) => d.severity === "error").length;
  const w = r.diagnostics.filter((d) => d.severity === "warning").length;
  return { e, w, total: r.diagnostics.length };
};
const ms = (t) => (t < 1 ? t.toFixed(2) : t < 10 ? t.toFixed(1) : Math.round(t).toString());

// ---- copy buttons ---------------------------------------------------------------

function copyButtons() {
  document.addEventListener("click", async (e) => {
    const button = e.target.closest("button[data-copy], #pg-copy");
    if (!button || button.disabled) return;
    const source = button.id === "pg-copy" ? pg.copyText : document.querySelector(button.dataset.copy)?.textContent;
    if (source == null) return;
    try {
      await navigator.clipboard.writeText(source);
      flash(button, "done");
    } catch {
      flash(button, "failed");
    }
  });
}
function flash(button, cls) {
  const text = button.classList.contains("text");
  if (text) button.textContent = cls === "done" ? "Copied" : "Failed";
  button.classList.add(cls);
  setTimeout(() => {
    button.classList.remove(cls);
    if (text) button.textContent = "Copy";
  }, 1600);
}

// ---- tabs: arrow keys move between tabs --------------------------------------------

function tabKeys(tabs, select) {
  tabs.forEach((tab, i) => {
    tab.addEventListener("click", () => select(tab));
    tab.addEventListener("keydown", (e) => {
      const step = { ArrowRight: 1, ArrowLeft: -1, Home: -i, End: tabs.length - 1 - i }[e.key];
      if (step === undefined) return;
      e.preventDefault();
      const next = tabs[(i + step + tabs.length) % tabs.length];
      next.focus();
      select(next);
    });
  });
}
function markTabs(tabs, active) {
  for (const t of tabs) {
    const on = t === active;
    t.setAttribute("aria-selected", String(on));
    t.tabIndex = on ? 0 : -1;
  }
}

// ---- hero: the class, checked with the profile of the tab -------------------------

const HERO_FILE = "zcl_flight_check.clas.abap";

function hero() {
  const tabs = [...document.querySelectorAll("#hero-window [role=tab]")];
  const panes = $("hero-panes");
  let seq = 0;
  const show = async (tab) => {
    markTabs(tabs, tab);
    panes.setAttribute("aria-labelledby", tab.id);
    const profile = tab.dataset.profile;
    const mine = ++seq;
    try {
      const source = await sample(HERO_FILE);
      const r = await ask({ op: "lint", name: HERO_FILE, source, profile, fix: false });
      if (mine !== seq) return;
      $("hero-code").innerHTML = rows(source, "abap", r.diagnostics);
      $("hero-cmd").textContent = `kirigami ${HERO_FILE}`;
      $("hero-out").innerHTML = `<span class="dim"># kirigami.toml: extends = "${profile}"</span>\n${pretty(r.outputs.pretty.trimEnd())}`;
      const c = counts(r);
      $("hero-status").textContent = `${plural(c.total, "finding")} with ${profile}, ${r.rules} rules, in ${ms(r.ms)} ms`;
    } catch {
      /* the filled-in view stays */
    }
  };
  tabKeys(tabs, show);
  // the build filled in "clean"; check again here, so the timing is this browser's
  show(tabs.find((t) => t.getAttribute("aria-selected") === "true"));
}

// ---- the rule catalog: filled in at build time, filtered here -----------------------

function catalog() {
  const search = $("rule-search");
  const rowsOf = () => [...document.querySelectorAll("#rule-rows tr")];
  const apply = () => {
    const q = search.value.trim().toLowerCase();
    const profile = document.querySelector("input[name=rule-filter]:checked").value;
    let shown = 0;
    const all = rowsOf();
    for (const tr of all) {
      const hit = (!q || tr.dataset.search.includes(q)) && (profile === "any" || tr.dataset.profiles.split(" ").includes(profile));
      tr.hidden = !hit;
      if (hit) shown++;
    }
    $("rule-shown").textContent = shown === all.length ? `${plural(all.length, "rule")}.` : `${shown} of ${plural(all.length, "rule")}.`;
  };
  search.addEventListener("input", apply);
  for (const r of document.querySelectorAll("input[name=rule-filter]")) r.addEventListener("change", apply);
  apply();
}

// ---- outputs: one report, four formats -----------------------------------------------

const OUT_FILE = "zr_legacy_report.prog.abap";

function outputs() {
  const tabs = [...document.querySelectorAll("#out-tabs [role=tab]")];
  const body = $("out-body");
  let report = null;
  const paint = {
    pretty: (t) => pretty(t),
    compact: (t) => compact(t),
    json: (t) => json(JSON.stringify(JSON.parse(t), null, 2)),
    sarif: (t) => json(JSON.stringify(JSON.parse(t), null, 2)),
  };
  const show = async (tab) => {
    markTabs(tabs, tab);
    body.setAttribute("aria-labelledby", tab.id);
    const format = tab.dataset.format;
    $("out-cmd").textContent = format === "pretty" ? `kirigami ${OUT_FILE}` : `kirigami ${OUT_FILE} --format ${format}`;
    try {
      report ??= await ask({ op: "lint", name: OUT_FILE, source: await sample(OUT_FILE), profile: "clean", fix: false });
      $("out-text").innerHTML = paint[format](report.outputs[format].trimEnd());
    } catch {
      $("out-text").textContent = "kirigami.wasm could not be loaded.";
    }
  };
  tabKeys(tabs, show);
}

// ---- playground ----------------------------------------------------------------------

const EXAMPLES = {
  class: "zcl_flight_check.clas.abap",
  report: "zr_legacy_report.prog.abap",
  cds: "zi_flight.ddls.asddls",
};
const FILE_MAX = 2_000_000;
const HIGHLIGHT_MAX = 200_000;
const LOAD_ERROR = "The playground could not load kirigami.wasm. Install kirigami to try it locally.";

const pg = { copyText: null, result: null, seq: 0, timer: 0, source: "" };

const radio = (name) => document.querySelector(`input[name="${name}"]:checked`)?.value;

function paintInput() {
  const input = $("pg-input");
  const text = input.value;
  const lang = langOf($("pg-name").value);
  $("pg-highlight").innerHTML = text.length > HIGHLIGHT_MAX ? esc(text) : `${highlight(text, lang)}\n`;
  syncScroll();
}
function syncScroll() {
  const input = $("pg-input");
  const hl = $("pg-highlight");
  hl.scrollTop = input.scrollTop;
  hl.scrollLeft = input.scrollLeft;
}

function schedule() {
  clearTimeout(pg.timer);
  pg.timer = setTimeout(run, 120);
}

function setStatus(html, error = false) {
  const s = $("pg-status");
  s.innerHTML = html;
  s.classList.toggle("error", error);
}

async function run() {
  const source = $("pg-input").value;
  const name = $("pg-name").value.trim() || "zplayground.prog.abap";
  const profile = radio("pg-profile");
  const fix = radio("pg-mode") === "fix";
  $("pg-window").dataset.mode = fix ? "fix" : "check";
  const mine = ++pg.seq;
  try {
    const r = await ask({ op: "lint", name, source, profile, fix });
    if (mine !== pg.seq) return;
    pg.result = r;
    pg.source = source;
    pg.name = name;
    renderOutput();
    const c = counts(r);
    const what = fix
      ? `${plural(r.applied, "fix", "fixes")} applied, ${plural(c.total, "finding")} left`
      : `<span class="${c.e ? "n-error" : ""}">${plural(c.e, "error")}</span>, <span class="${c.w ? "n-warning" : ""}">${plural(c.w, "warning")}</span>`;
    setStatus(`Checked with <strong>${profile}</strong> (${r.rules} rules) in <span class="t">${ms(r.ms)}</span> ms: ${what}.`);
    announce(fix ? `${r.applied} fixes applied, ${c.total} findings left` : `${c.total} findings`);
    badge();
  } catch (e) {
    if (mine !== pg.seq) return;
    setStatus(e.message === "load" ? LOAD_ERROR : e.message === "timeout" ? "kirigami took too long on this input and was restarted." : "kirigami stopped on this input. Please report it with the code on GitHub.", true);
  }
}

function renderOutput() {
  const r = pg.result;
  if (!r) return;
  const out = $("pg-output");
  const view = radio("pg-view");
  const fix = radio("pg-mode") === "fix";
  const lang = langOf(pg.name);
  out.className = "code-area output";
  if (view === "findings") {
    out.setAttribute("aria-label", fix ? "Fixed code" : "Findings");
    if (fix) {
      const fixed = r.fixed ?? pg.source;
      pg.copyText = fixed;
      out.classList.add("findings");
      out.innerHTML = r.fixed
        ? `<div class="rows diff">${diffRows(pg.source, fixed, lang)}</div>`
        : `<p class="ok">No safe fix applies with this profile.</p><div class="rows">${rows(pg.source, lang, r.diagnostics)}</div>`;
    } else {
      pg.copyText = r.outputs.compact;
      out.classList.add("findings");
      out.innerHTML = r.diagnostics.length
        ? `<div class="rows">${rows(pg.source, lang, r.diagnostics)}</div>`
        : `<p class="ok">No findings with ${esc(r.profile)}.</p><div class="rows">${rows(pg.source, lang, [])}</div>`;
    }
  } else {
    const text = r.outputs[view].trimEnd();
    pg.copyText = text;
    out.classList.add("plain", "term-body");
    out.setAttribute("aria-label", `Output, ${view}`);
    out.innerHTML = view === "pretty" ? pretty(text) : view === "compact" ? compact(text) : json(JSON.stringify(JSON.parse(text), null, 2));
  }
  $("pg-copy").disabled = false;
}

let announceTimer = 0;
function announce(text) {
  clearTimeout(announceTimer);
  announceTimer = setTimeout(() => ($("announce").textContent = text), 1200);
}

async function loadExample(key) {
  const file = EXAMPLES[key];
  try {
    $("pg-input").value = await sample(file);
  } catch {
    $("pg-input").value = "";
  }
  $("pg-name").value = file;
  paintInput();
  schedule();
}

async function openFile(file) {
  if (!file) return;
  if (file.size > FILE_MAX) return setStatus(`${esc(file.name)} is larger than 2 MB; the playground is for single files.`, true);
  $("pg-input").value = await file.text();
  // an abapGit name tells kirigami the object type; anything else is a program
  $("pg-name").value = /\.(abap|asddls|asddlxs|asdcls|asbdef|srvdsrv)$/i.test(file.name) ? file.name : "zplayground.prog.abap";
  paintInput();
  schedule();
}

// On small screens, the two panes become tabs.
const panes = {
  tabs: () => [$("pg-tab-in"), $("pg-tab-out")],
  set(tab) {
    const [inTab, outTab] = panes.tabs();
    markTabs(panes.tabs(), tab);
    $("pg-pane-in").hidden = tab !== inTab;
    $("pg-pane-out").hidden = tab !== outTab;
    if (tab === outTab) $("pg-badge").classList.remove("on");
  },
  init() {
    const mq = matchMedia("(max-width: 56rem)");
    const apply = () => {
      const tabbed = mq.matches;
      $("pg").classList.toggle("tabbed", tabbed);
      $("pg-tabs").hidden = !tabbed;
      if (tabbed) panes.set(panes.tabs()[0]);
      else {
        $("pg-pane-in").hidden = false;
        $("pg-pane-out").hidden = false;
      }
    };
    tabKeys(panes.tabs(), panes.set);
    mq.addEventListener("change", apply);
    apply();
  },
};
function badge() {
  if ($("pg").classList.contains("tabbed") && $("pg-pane-out").hidden) $("pg-badge").classList.add("on");
}

function playground() {
  const input = $("pg-input");
  input.addEventListener("input", () => {
    paintInput();
    schedule();
  });
  input.addEventListener("scroll", syncScroll);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Tab" && !e.shiftKey && !input.dataset.escaped) {
      e.preventDefault();
      document.execCommand("insertText", false, "  ");
    }
    if (e.key === "Escape") input.dataset.escaped = "1";
  });
  input.addEventListener("blur", () => delete input.dataset.escaped);
  $("pg-name").addEventListener("input", () => {
    paintInput();
    schedule();
  });
  $("pg-example").addEventListener("change", (e) => loadExample(e.target.value));
  for (const name of ["pg-profile", "pg-mode"]) for (const r of document.querySelectorAll(`input[name=${name}]`)) r.addEventListener("change", run);
  for (const r of document.querySelectorAll("input[name=pg-view]")) r.addEventListener("change", renderOutput);
  $("pg-open").addEventListener("click", () => $("pg-file").click());
  $("pg-file").addEventListener("change", (e) => openFile(e.target.files[0]));
  const editor = $("pg-editor");
  editor.addEventListener("dragover", (e) => {
    e.preventDefault();
    editor.classList.add("drop");
  });
  editor.addEventListener("dragleave", () => editor.classList.remove("drop"));
  editor.addEventListener("drop", (e) => {
    e.preventDefault();
    editor.classList.remove("drop");
    openFile(e.dataTransfer.files[0]);
  });
  panes.init();
  loadExample("class");
}

// ---- speed: measured here ----------------------------------------------------------

function speed() {
  const box = $("measure");
  box.hidden = false;
  $("measure-button").addEventListener("click", async (e) => {
    const button = e.currentTarget;
    button.disabled = true;
    $("measure-out").textContent = "Measuring…";
    try {
      const source = $("pg-input").value || (await sample(HERO_FILE));
      const name = $("pg-name").value || HERO_FILE;
      await ask({ op: "bench", name, source, profile: "all", runs: 10 });
      const { times } = await ask({ op: "bench", name, source, profile: "all", runs: 100 });
      times.sort((a, b) => a - b);
      const median = times[Math.floor(times.length / 2)];
      const lines = source.split("\n").length;
      $("measure-out").innerHTML = `Median <strong>${ms(median)} ms</strong> for ${plural(lines, "line")} with profile all, in WebAssembly in this browser, on one thread.`;
    } catch {
      $("measure-out").textContent = "kirigami.wasm could not be loaded.";
    }
    button.disabled = false;
  });
}

// ---- install tabs ------------------------------------------------------------------

function installTabs() {
  const inst = $("inst");
  const panels = [...inst.querySelectorAll(".inst-panel")];
  const bar = document.createElement("div");
  bar.className = "inst-tabs";
  bar.setAttribute("role", "tablist");
  bar.setAttribute("aria-label", "Ways to install");
  const tabs = panels.map((p) => {
    const t = document.createElement("button");
    t.type = "button";
    t.setAttribute("role", "tab");
    t.id = `${p.id}-tab`;
    t.setAttribute("aria-controls", p.id);
    t.textContent = p.querySelector("h3").textContent;
    p.setAttribute("role", "tabpanel");
    p.setAttribute("aria-labelledby", t.id);
    bar.append(t);
    return t;
  });
  inst.prepend(bar);
  inst.classList.add("tabbed");
  const select = (tab) => {
    markTabs(tabs, tab);
    panels.forEach((p, i) => (p.hidden = tabs[i] !== tab));
  };
  tabKeys(tabs, select);
  select(tabs[0]);
}

// ---- scroll containers get a tab stop ------------------------------------------------

function scrollers() {
  for (const el of document.querySelectorAll("[data-scroll]")) {
    const update = () => (el.tabIndex = el.scrollHeight > el.clientHeight || el.scrollWidth > el.clientWidth ? 0 : -1);
    new ResizeObserver(update).observe(el);
  }
}

// ---- entrances: once, as a group comes into view ---------------------------------------

function entrances() {
  if (reduced || !("IntersectionObserver" in window)) return;
  document.documentElement.classList.add("rise");
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        const items = [...e.target.querySelectorAll("[data-rise]")];
        if (e.target.matches("[data-rise]")) items.unshift(e.target);
        items.forEach((el, i) => {
          el.style.setProperty("--d", `${Math.min(i, 6) * 70}ms`);
          el.classList.add("in");
        });
        io.unobserve(e.target);
      }
    },
    { rootMargin: "0px 0px -12% 0px" },
  );
  for (const s of document.querySelectorAll("main > section")) io.observe(s);
}

// ---- a light that follows the pointer over a tile -------------------------------------

function tileLight() {
  if (!matchMedia("(hover: hover)").matches) return;
  document.addEventListener("pointermove", (e) => {
    const tile = e.target.closest?.(".tile");
    if (!tile) return;
    const r = tile.getBoundingClientRect();
    tile.style.setProperty("--mx", `${e.clientX - r.left}px`);
    tile.style.setProperty("--my", `${e.clientY - r.top}px`);
  });
}

// ---- the hero window lays itself flat as the page scrolls -------------------------------

function heroTilt() {
  if (reduced) return;
  const stage = $("hero-stage");
  const heroEl = document.querySelector(".hero");
  let ticking = false;
  const update = () => {
    const r = stage.getBoundingClientRect();
    const p = Math.min(1, Math.max(0, 1 - (r.top - innerHeight * 0.2) / (innerHeight * 0.6)));
    stage.style.setProperty("--p", p.toFixed(3));
    heroEl.classList.toggle("paused", r.bottom < 0);
    ticking = false;
  };
  addEventListener(
    "scroll",
    () => {
      if (!ticking) requestAnimationFrame(update);
      ticking = true;
    },
    { passive: true },
  );
  update();
}

// ---- start -------------------------------------------------------------------------------

copyButtons();
installTabs();
catalog();
scrollers();
entrances();
tileLight();
heroTilt();
hero();
outputs();
playground();
speed();
