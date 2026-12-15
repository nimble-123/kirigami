// kirigami website: turning sources and findings into HTML. Pure functions,
// shared by the page (app.js) and by the build (fill.mjs), which fills the
// views the page shows without scripting from the same code, so both always
// look alike.

export const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

// Keywords for the highlighting. A base list of statements and additions,
// plus the words kirigami's parsers know (keywords.js, from site/build.sh).
const ABAP_BASE =
  "ABSTRACT ADD ALIASES AND APPEND ASSIGN AT AUTHORITY-CHECK BEGIN BREAK-POINT CALL CASE CATCH CHECK CLASS CLEANUP CLEAR CLOSE COLLECT COMMIT COMPUTE CONCATENATE CONDENSE CONSTANTS CONTINUE CREATE DATA DEFINITION DELETE DESCRIBE DIVIDE DO ELSE ELSEIF END ENDCASE ENDCLASS ENDDO ENDFORM ENDFUNCTION ENDIF ENDINTERFACE ENDLOOP ENDMETHOD ENDMODULE ENDSELECT ENDTRY ENDWHILE EVENTS EXIT EXPORTING FIELD-SYMBOLS FINAL FORM FREE FROM FUNCTION IF IMPLEMENTATION IMPORTING INCLUDE INHERITING INSERT INTERFACE INTERFACES INTO LOOP METHOD METHODS MODIFY MODULE MOVE MULTIPLY NEW NOT OBJECT OF OPEN OR PARAMETERS PERFORM PRIVATE PROTECTED PUBLIC RAISE RAISING READ REDEFINITION REF REPORT RETURN RETURNING ROLLBACK SECTION SELECT SELECT-OPTIONS SORT SPLIT START-OF-SELECTION STATICS SUBTRACT TABLE TABLES TRY TYPE TYPES UPDATE USING VALUE WHEN WHERE WHILE WRITE";
const CDS_BASE =
  "abstract and as association behavior by case cast composition define entity extend from implementation inner join key left managed on or parameters projection redirected root select to view where with";

let keywordSets = null;
function keywords() {
  if (keywordSets) return keywordSets;
  const extra = globalThis.KEYWORDS ?? { abap: "", cds: "" };
  keywordSets = {
    abap: new Set(`${ABAP_BASE} ${extra.abap}`.split(/\s+/).filter(Boolean)),
    cds: new Set(`${CDS_BASE} ${extra.cds}`.toLowerCase().split(/\s+/).filter(Boolean)),
  };
  return keywordSets;
}

/** The language of an abapGit file name: "cds" for the CDS family, else "abap". */
export function langOf(name) {
  return /\.(asddls|asddlxs|asdcls|asbdef|srvdsrv|acds)$/i.test(name) ? "cds" : "abap";
}

/**
 * Splits one line into classed segments: [{ text, cls }] with cls one of
 * "", "kw", "str", "num", "com", "ann". Good enough for a playground; the
 * linter itself never sees this.
 */
export function segments(line, lang) {
  const out = [];
  const push = (text, cls = "") => {
    if (!text) return;
    const last = out[out.length - 1];
    if (last && last.cls === cls) last.text += text;
    else out.push({ text, cls });
  };
  const kw = keywords()[lang];
  if (lang === "abap" && line.startsWith("*")) return [{ text: line, cls: "com" }];
  let i = 0;
  while (i < line.length) {
    const c = line[i];
    const rest = line.slice(i);
    if ((lang === "abap" && c === '"') || (lang === "cds" && rest.startsWith("//"))) {
      push(rest, "com");
      break;
    }
    if (lang === "abap" && (c === "'" || c === "`" || c === "|")) {
      let j = i + 1;
      while (j < line.length && line[j] !== c) j += line[j] === "\\" && c === "|" ? 2 : 1;
      push(line.slice(i, j + 1), "str");
      i = j + 1;
      continue;
    }
    if (lang === "cds" && c === "'") {
      const j = line.indexOf("'", i + 1);
      const end = j < 0 ? line.length : j + 1;
      push(line.slice(i, end), "str");
      i = end;
      continue;
    }
    if (lang === "cds" && c === "@") {
      const m = /^@[\w.]+/.exec(rest);
      push(m[0], "ann");
      i += m[0].length;
      continue;
    }
    if (lang === "abap" && rest.startsWith("##")) {
      const m = /^##[\w]+(\[[^\]]*\])*/.exec(rest);
      push(m[0], "ann");
      i += m[0].length;
      continue;
    }
    const word = /^[A-Za-z_\/$#][\w\/$#-]*/.exec(rest);
    if (word) {
      let w = word[0];
      // a word ends before a dash that is not part of a known keyword: ls_x-field
      const kwText = lang === "abap" ? w.toUpperCase() : w.toLowerCase();
      const prev = line[i - 1];
      const component = prev === "-" || prev === "~" || (prev === ">" && line[i - 2] === "-");
      push(w, !component && kw.has(kwText) ? "kw" : "");
      i += w.length;
      continue;
    }
    const num = /^\d+/.exec(rest);
    if (num) {
      const prev = line[i - 1];
      push(num[0], prev && /[\w-]/.test(prev) ? "" : "num");
      i += num[0].length;
      continue;
    }
    push(c);
    i += 1;
  }
  return out;
}

const segHtml = (s) => (s.cls ? `<span class="${s.cls}">${esc(s.text)}</span>` : esc(s.text));

/** One highlighted line as HTML. */
export function highlightLine(line, lang) {
  return segments(line, lang).map(segHtml).join("");
}

/** A whole text, highlighted, as HTML (for the editor's backdrop). */
export function highlight(text, lang) {
  return text
    .split("\n")
    .map((l) => highlightLine(l, lang))
    .join("\n");
}

/**
 * One line with the ranges of findings underlined: `marks` is a list of
 * { from, to, severity } in 0-based UTF-16 columns of this line.
 */
function markedLine(line, lang, marks) {
  if (!marks.length) return highlightLine(line, lang);
  const cuts = new Set([0, line.length]);
  for (const m of marks) {
    cuts.add(Math.min(m.from, line.length));
    cuts.add(Math.min(m.to, line.length));
  }
  const at = [...cuts].sort((a, b) => a - b);
  // segments, split at every cut
  const parts = [];
  let pos = 0;
  for (const s of segments(line, lang)) {
    let start = pos;
    const end = pos + s.text.length;
    for (const c of at) {
      if (c > start && c < end) {
        parts.push({ text: line.slice(start, c), cls: s.cls, at: start });
        start = c;
      }
    }
    parts.push({ text: line.slice(start, end), cls: s.cls, at: start });
    pos = end;
  }
  let html = "";
  for (const p of parts) {
    const hit = marks.filter((m) => p.at >= m.from && p.at < m.to);
    const inner = segHtml(p);
    if (!hit.length) html += inner;
    else {
      const sev = hit.some((m) => m.severity === "error") ? "error" : hit.some((m) => m.severity === "warning") ? "warning" : "info";
      html += `<u class="sq ${sev}">${inner}</u>`;
    }
  }
  // a finding at the end of a line (or on an empty line) gets a visible caret
  for (const m of marks) {
    if (m.from >= line.length) html += `<u class="sq ${m.severity} empty"> </u>`;
  }
  return html;
}

/** The link to a rule's description; abaplint's, kirigami's model. */
export const ruleUrl = (rule) => `https://rules.abaplint.org/${encodeURIComponent(rule)}/`;

/**
 * The source with its findings: numbered rows, the ranges underlined, and
 * below each line the findings that start there. `diagnostics` as from
 * kirigami.wasm (1-based lines and columns). With `notes: false`, only the
 * underlines.
 */
export function rows(text, lang, diagnostics, { notes = true } = {}) {
  const lines = text.replace(/\n$/, "").split("\n");
  const marks = lines.map(() => []);
  const starting = lines.map(() => []);
  for (const d of diagnostics) {
    const first = Math.min(d.line, lines.length) - 1;
    const last = Math.min(Math.max(d.endLine, d.line), lines.length) - 1;
    starting[first].push(d);
    for (let l = first; l <= last; l++) {
      const from = l === first ? d.column - 1 : 0;
      let to = l === last ? d.endColumn - 1 : lines[l].length;
      if (to <= from) to = from + 1;
      marks[l].push({ from, to, severity: d.severity });
    }
  }
  let html = "";
  lines.forEach((line, i) => {
    const sev = starting[i].length
      ? starting[i].some((d) => d.severity === "error")
        ? " error"
        : starting[i].some((d) => d.severity === "warning")
          ? " warning"
          : " info"
      : "";
    html += `<div class="ln${sev}"><span class="gut">${i + 1}</span><span class="src">${markedLine(line, lang, marks[i])}</span></div>`;
    if (notes) {
      for (const d of starting[i]) {
        html += `<div class="ln finding ${d.severity}"><span class="gut"></span><span class="src"><span class="mark" aria-hidden="true">↳ </span><span class="sev">${d.severity}</span>[<a class="rule" href="${ruleUrl(d.rule)}">${esc(d.rule)}</a>]: ${esc(d.message)}${d.fix ? ` <span class="fixable" title="${esc(d.fix.title)}">fix</span>` : ""}</span></div>`;
      }
    }
  });
  return html;
}

/** Plain text with the colours of kirigami's `pretty` output (rustc style). */
export function pretty(text) {
  return text
    .split("\n")
    .map((l) => {
      let m;
      if ((m = /^(error|warning|info)\[([^\]]+)\]: (.*)$/.exec(l))) {
        const cls = m[1] === "error" ? "red" : m[1] === "warning" ? "yellow" : "cyan";
        return `<span class="b ${cls}">${m[1]}[${esc(m[2])}]</span><span class="b">: ${esc(m[3])}</span>`;
      }
      if ((m = /^(\s*)(--&gt;|-->)(.*)$/.exec(l))) return `${m[1]}<span class="accent">--></span>${esc(m[3])}`;
      if ((m = /^(\s*\d*\s*)\|(.*)$/.exec(l))) {
        const body = m[2];
        if (/^\s*[\^-][\^\s-]*(.*)$/.test(body) && !/[A-Za-z0-9]/.test(body.replace(/[\^\s-]+/, "").slice(0, 1))) {
          return `<span class="accent">${esc(m[1])}|</span><span class="caretline">${esc(body)}</span>`;
        }
        return `<span class="accent">${esc(m[1])}|</span>${esc(body)}`;
      }
      if ((m = /^(\s*= )(help|note)(:.*)$/.exec(l))) return `<span class="accent">${esc(m[1])}</span><span class="b">${m[2]}</span>${esc(m[3])}`;
      if (/^\d+ errors?, \d+ warnings?/.test(l)) return `<span class="b">${esc(l)}</span>`;
      return esc(l);
    })
    .join("\n");
}

/** JSON and SARIF, lightly coloured. */
export function json(text) {
  return esc(text).replace(/(&quot;(?:[^&]|&(?!quot;))*?&quot;)(\s*:)?|\b(-?\d+(?:\.\d+)?)\b|\b(true|false|null)\b/g, (all, str, colon, num, lit) => {
    if (str) return colon ? `<span class="key">${str}</span>${colon}` : `<span class="str">${str}</span>`;
    if (num) return `<span class="num">${num}</span>`;
    return `<span class="kw">${lit}</span>`;
  });
}

/** The compact output: `file:line:column: severity rule message`. */
export function compact(text) {
  return text
    .split("\n")
    .map((l) => {
      const m = /^([^:]+:\d+:\d+): (error|warning|info) (\S+) (.*)$/.exec(l);
      if (!m) return esc(l);
      const cls = m[2] === "error" ? "red" : m[2] === "warning" ? "yellow" : "cyan";
      return `<span class="dim">${esc(m[1])}:</span> <span class="${cls}">${m[2]}</span> <span class="b">${esc(m[3])}</span> ${esc(m[4])}`;
    })
    .join("\n");
}

/** A line diff of `before` and `after` (longest common subsequence). */
export function diff(before, after) {
  const a = before.replace(/\n$/, "").split("\n");
  const b = after.replace(/\n$/, "").split("\n");
  const n = a.length;
  const m = b.length;
  const len = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) len[i][j] = a[i] === b[j] ? len[i + 1][j + 1] + 1 : Math.max(len[i + 1][j], len[i][j + 1]);
  const out = [];
  let i = 0;
  let j = 0;
  while (i < n || j < m) {
    if (i < n && j < m && a[i] === b[j]) out.push({ op: " ", text: a[i++], left: i, right: ++j });
    else if (i < n && (j >= m || len[i + 1][j] >= len[i][j + 1])) out.push({ op: "-", text: a[i++], left: i });
    else out.push({ op: "+", text: b[j++], right: j });
  }
  return out;
}

/** The diff as rows: unchanged lines dimmed, removals red, additions orange. */
export function diffRows(before, after, lang) {
  return diff(before, after)
    .map((d) => {
      const cls = d.op === "+" ? " add" : d.op === "-" ? " del" : "";
      const sign = d.op === " " ? " " : d.op;
      return `<div class="ln${cls}"><span class="gut">${d.left ?? ""}</span><span class="gut">${d.right ?? ""}</span><span class="sign" aria-hidden="true">${sign}</span><span class="src">${highlightLine(d.text, lang)}</span></div>`;
    })
    .join("");
}

/** The rule catalog as table rows. */
export function ruleRows(rules) {
  const groups = { syntax: "Syntax", styleguide: "Styleguide", whitespace: "Whitespace", naming: "Naming", security: "Security", performance: "Performance", single_file: "Single file", quickfix: "Quick fix", other: "Other" };
  return rules
    .map(
      (r) =>
        `<tr data-profiles="${r.profiles.join(" ")}" data-search="${esc(`${r.id} ${r.title} ${r.group}`.toLowerCase())}"><th scope="row"><a href="${ruleUrl(r.id)}"><code>${esc(r.id)}</code></a><span class="rule-title">${esc(r.title)}</span></th><td>${esc(groups[r.group] ?? r.group)}</td><td><span class="sev-tag ${r.severity}">${r.severity}</span></td><td class="profiles">${["recommended", "clean", "all"]
          .map((p) => `<span class="pf${r.profiles.includes(p) ? " on" : ""}" title="${r.profiles.includes(p) ? "in" : "not in"} ${p}">${p}</span>`)
          .join("")}</td></tr>`,
    )
    .join("");
}

/** "3 findings" with the right plural. */
export const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
