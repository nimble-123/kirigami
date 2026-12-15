// Web Worker for the website: runs kirigami (WebAssembly, see
// crates/kirigami_wasm) off the main thread, so a large input cannot freeze
// the page. app.js terminates and restarts this worker when a run takes too
// long or the module aborts.
//
// Messages in:  { id, op: "lint", name, source, profile, fix }
//               { id, op: "rules" }
//               { id, op: "bench", name, source, profile, runs }
// Messages out: { type: "ready" } | { type: "load-error" }
//               { type: "result", id, result } | { type: "panic", id }

const PROFILES = { recommended: 0, clean: 1, all: 2 };
let wasm = null;
const WARMUP = `CLASS zcl_warmup DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS run IMPORTING iv_n TYPE i RETURNING VALUE(rv) TYPE i.
ENDCLASS.
CLASS zcl_warmup IMPLEMENTATION.
  METHOD run.
    DATA lv TYPE i.
    IF iv_n EQ 0.
      RETURN.
    ENDIF.
    MOVE iv_n TO lv.
    LOOP AT VALUE string_table( ( \`a\` ) ) INTO DATA(ls).
      rv = rv + strlen( ls ) * lv.
    ENDLOOP.
  ENDMETHOD.
ENDCLASS.
`;

async function load() {
  try {
    const res = await fetch("kirigami.wasm");
    if (!res.ok) throw new Error(`kirigami.wasm: HTTP ${res.status}`);
    const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
    wasm = instance.exports;
    // The first runs set up the engine (thread pool, rule registry) and let
    // the browser compile the hot code in its optimizing tier; do that now,
    // so that no visible run pays for it.
    for (let i = 0; i < 8; i++) lint("zcl_warmup.clas.abap", WARMUP, "all", i % 2 === 1);
    postMessage({ type: "ready" });
  } catch {
    postMessage({ type: "load-error" });
  }
}

/** Copies `text` into a buffer of the module: [pointer, length]. */
function put(text) {
  const bytes = new TextEncoder().encode(text);
  const ptr = wasm.alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
  return [ptr, bytes.length];
}

/** Reads the JSON result at `res` and frees it. */
function take(res) {
  const len = wasm.result_len();
  const json = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, res, len));
  wasm.dealloc(res, len);
  return JSON.parse(json);
}

function lint(name, source, profile, fix) {
  const [np, nl] = put(name);
  const [sp, sl] = put(source);
  return take(wasm.lint(np, nl, sp, sl, PROFILES[profile] ?? 0, fix ? 1 : 0));
}

const ready = load();

onmessage = async ({ data: m }) => {
  await ready;
  if (!wasm) return postMessage({ type: "load-error" });
  try {
    let result;
    if (m.op === "rules") result = take(wasm.rules());
    else if (m.op === "bench") {
      const times = [];
      for (let i = 0; i < m.runs; i++) {
        const t = performance.now();
        lint(m.name, m.source, m.profile, false);
        times.push(performance.now() - t);
      }
      result = { times };
    } else {
      const t = performance.now();
      result = lint(m.name, m.source, m.profile, m.fix);
      result.ms = performance.now() - t;
    }
    postMessage({ type: "result", id: m.id, result });
  } catch {
    // wasm32 has no unwinding: a panic traps, and the instance is unusable
    postMessage({ type: "panic", id: m.id });
  }
};
