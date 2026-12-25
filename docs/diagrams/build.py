#!/usr/bin/env python3
"""Erzeugt die Architekturdiagramme von kirigami (hell und dunkel).

Stil: diagram-design Skill (https://github.com/cathrynlavery/diagram-design)
mit dem Profil `kirigami` (docs/diagrams/style-kirigami.md).
Icons: Tabler Icons (MIT), übernommen aus dem diagram-design Skill.

    python3 docs/diagrams/build.py
"""
from pathlib import Path

OUT = Path(__file__).resolve().parent

PALETTE = {
    "light": dict(paper="#e1e2e7", paper2="#d5d6db", ink="#343b58", ink_rgb="52,59,88",
                  muted="#40445a", soft="#52566e", backend="#ffffff",
                  accent="#9a4f00", accent_rgb="154,79,0", link="#7a4100"),
    "dark": dict(paper="#1a1b26", paper2="#16161e", ink="#c0caf5", ink_rgb="192,202,245",
                 muted="#a9b1d6", soft="#8b92b8", backend="#24283b",
                 accent="#ff9e64", accent_rgb="255,158,100", link="#ffb98c"),
}

SANS = "'Geist', system-ui, sans-serif"
MONO = "'Geist Mono', ui-monospace, monospace"
FONT_LINK = ('<link href="https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1'
             '&family=Geist:wght@400;500;600&family=Geist+Mono:wght@400;500;600&display=swap" rel="stylesheet">')

ICONS = {
    "search": "<path d=\"M3 10a7 7 0 1 0 14 0a7 7 0 1 0 -14 0\" /> <path d=\"M21 21l-6 -6\" />",
    "file": "<path d=\"M14 3v4a1 1 0 0 0 1 1h4\" /> <path d=\"M17 21h-10a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2h7l5 5v11a2 2 0 0 1 -2 2\" />",
    "database": "<path d=\"M4 6a8 3 0 1 0 16 0a8 3 0 1 0 -16 0\" /> <path d=\"M4 6v6a8 3 0 0 0 16 0v-6\" /> <path d=\"M4 12v6a8 3 0 0 0 16 0v-6\" />",
    "bug": "<path d=\"M9 9v-1a3 3 0 0 1 6 0v1\" /> <path d=\"M8 9h8a6 6 0 0 1 1 3v3a5 5 0 0 1 -10 0v-3a6 6 0 0 1 1 -3\" /> <path d=\"M3 13l4 0\" /> <path d=\"M17 13l4 0\" /> <path d=\"M12 20l0 -6\" /> <path d=\"M4 19l3.35 -2\" /> <path d=\"M20 19l-3.35 -2\" /> <path d=\"M4 7l3.75 2.4\" /> <path d=\"M20 7l-3.75 2.4\" />",
    "firewall": "<path d=\"M4 6a2 2 0 0 1 2 -2h12a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2l0 -12\" /> <path d=\"M4 8h16\" /> <path d=\"M20 12h-16\" /> <path d=\"M4 16h16\" /> <path d=\"M9 4v4\" /> <path d=\"M14 8v4\" /> <path d=\"M8 12v4\" /> <path d=\"M16 12v4\" /> <path d=\"M11 16v4\" />",
    "terminal": "<path d=\"M5 7l5 5l-5 5\" /> <path d=\"M12 19l7 0\" />"
}


def page(slug, eyebrow, title, desc, vb_w, vb_h, body, p):
    return f"""<!DOCTYPE html>
<html lang="de">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{title} · kirigami</title>
  {FONT_LINK}
  <style>
    *, *::before, *::after {{ box-sizing: border-box; margin: 0; padding: 0; }}
    body {{ font-family: {SANS}; background: {p['paper']}; color: {p['ink']}; padding: 3rem 2rem; }}
    .frame {{ max-width: {vb_w + 80}px; margin: 0 auto; }}
    .eyebrow {{ font-family: {MONO}; font-size: 0.66rem; font-weight: 500; letter-spacing: 0.18em;
               text-transform: uppercase; color: {p['muted']}; margin-bottom: 0.5rem; }}
    h1 {{ font-family: 'Instrument Serif', serif; font-size: 2rem; font-weight: 400;
         letter-spacing: -0.02em; line-height: 1.15; margin-bottom: 1.5rem; }}
    .scroll {{ overflow-x: auto; }}
    svg {{ width: 100%; min-width: {vb_w}px; display: block; }}
  </style>
</head>
<body>
  <div class="frame">
    <p class="eyebrow">{eyebrow}</p>
    <h1>{title}</h1>
    <div class="scroll">
    <svg viewBox="0 0 {vb_w} {vb_h}" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="{slug}-title {slug}-desc">
      <title id="{slug}-title">{title}</title>
      <desc id="{slug}-desc">{desc}</desc>
      <defs>
        <marker id="arrow" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto"><polygon points="0 0, 8 3, 0 6" fill="{p['muted']}"/></marker>
        <marker id="arrow-accent" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto"><polygon points="0 0, 8 3, 0 6" fill="{p['accent']}"/></marker>
        <marker id="arrow-link" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto"><polygon points="0 0, 8 3, 0 6" fill="{p['link']}"/></marker>
      </defs>
      <rect width="100%" height="100%" fill="{p['paper']}"/>
{body}
    </svg>
    </div>
  </div>
</body>
</html>
"""


def ink(p, a):
    return f"rgba({p['ink_rgb']},{a})"


def acc(p, a):
    return f"rgba({p['accent_rgb']},{a})"


def tag_w(text):
    # 7px Geist Mono, 0.08em tracking, 4px padding je Seite, auf 4 gerundet
    w = len(text) * (0.62 * 7 + 0.56) + 8
    return int((w + 3) // 4 * 4)


def node(p, x, y, w, h, kind, tag, name, sub):
    fill, stroke, dash, tag_col = {
        "focal": (acc(p, 0.10), p["accent"], "", p["accent"]),
        "backend": (p["backend"], p["ink"], "", p["ink"]),
        "store": (ink(p, 0.05), p["muted"], "", p["muted"]),
        "external": (ink(p, 0.03), ink(p, 0.30), "", p["soft"]),
        "input": (ink(p, 0.08), p["soft"], "", p["soft"]),
        "optional": (ink(p, 0.02), ink(p, 0.30), ' stroke-dasharray="4,3"', p["soft"]),
    }[kind]
    tw = tag_w(tag)
    cx = x + w // 2
    return f"""      <rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{p['paper']}"/>
      <rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{fill}" stroke="{stroke}" stroke-width="1"{dash}/>
      <rect x="{x + 8}" y="{y + 8}" width="{tw}" height="12" rx="2" fill="none" stroke="{tag_col}" stroke-opacity="0.6" stroke-width="0.8"/>
      <text x="{x + 8 + tw / 2:g}" y="{y + 17}" fill="{tag_col}" font-size="7" font-family="{MONO}" text-anchor="middle" letter-spacing="0.08em">{tag}</text>
      <text x="{cx}" y="{y + h // 2 + 6}" fill="{p['ink']}" font-size="12" font-weight="600" font-family="{SANS}" text-anchor="middle">{name}</text>
      <text x="{cx}" y="{y + h // 2 + 22}" fill="{p['muted']}" font-size="9" font-family="{MONO}" text-anchor="middle">{sub}</text>
"""


def arrow(p, d, style="muted"):
    col, mark, sw, dash = {
        "muted": (p["muted"], "arrow", "1.2", ""),
        "accent": (p["accent"], "arrow-accent", "1.4", ""),
        "dashed": (p["muted"], "arrow", "1", ' stroke-dasharray="4,3"'),
    }[style]
    return f'      <path d="{d}" fill="none" stroke="{col}" stroke-width="{sw}"{dash} marker-end="url(#{mark})"/>\n'


def label(p, cx, y, text, style="muted"):
    col = p["accent"] if style == "accent" else p["muted"]
    w = int((len(text) * (0.62 * 8 + 0.64) + 12 + 3) // 4 * 4)
    return (f'      <rect x="{cx - w / 2:g}" y="{y}" width="{w}" height="12" rx="2" fill="{p["paper"]}"/>\n'
            f'      <text x="{cx}" y="{y + 9}" fill="{col}" font-size="8" font-family="{MONO}" text-anchor="middle" letter-spacing="0.08em">{text}</text>\n')


def legend(p, y, items, x0=40, x1=920):
    s = f'      <line x1="{x0}" y1="{y}" x2="{x1}" y2="{y}" stroke="{ink(p, 0.12)}" stroke-width="0.8"/>\n'
    s += f'      <text x="{x0}" y="{y + 16}" fill="{p["muted"]}" font-size="8" font-family="{MONO}" letter-spacing="0.18em">LEGENDE</text>\n'
    x = x0
    for kind, text in items:
        if kind.startswith("arrow-"):
            st = kind[6:]
            col = p["accent"] if st == "accent" else p["muted"]
            mark = "arrow-accent" if st == "accent" else "arrow"
            dash = ' stroke-dasharray="4,3"' if st == "dashed" else ""
            s += f'      <line x1="{x}" y1="{y + 38}" x2="{x + 28}" y2="{y + 38}" stroke="{col}" stroke-width="1.2"{dash} marker-end="url(#{mark})"/>\n'
            tx = x + 36
        else:
            fill, stroke, dash = {
                "focal": (acc(p, 0.10), p["accent"], ""),
                "backend": (p["backend"], p["ink"], ""),
                "store": (ink(p, 0.05), p["muted"], ""),
                "external": (ink(p, 0.03), ink(p, 0.30), ""),
                "input": (ink(p, 0.08), p["soft"], ""),
                "optional": (ink(p, 0.02), ink(p, 0.30), ' stroke-dasharray="4,3"'),
            }[kind]
            s += f'      <rect x="{x}" y="{y + 32}" width="16" height="12" rx="2" fill="{fill}" stroke="{stroke}" stroke-width="1"{dash}/>\n'
            tx = x + 24
        s += f'      <text x="{tx}" y="{y + 41}" fill="{p["muted"]}" font-size="9" font-family="{SANS}">{text}</text>\n'
        x = tx + int(len(text) * 5.4 + 7) // 4 * 4 + 28
    return s


# --- 1. Systemkontext -------------------------------------------------------

def kontext(p):
    b = ""
    # Pfeile zuerst
    b += arrow(p, "M 216,104 H 288 Q 296,104 296,112 V 168 Q 296,176 304,176 H 376")
    b += arrow(p, "M 216,200 H 376")
    b += arrow(p, "M 216,296 H 288 Q 296,296 296,288 V 232 Q 296,224 304,224 H 376")
    b += arrow(p, "M 584,176 H 656 Q 664,176 664,168 V 112 Q 664,104 672,104 H 744", "accent")
    b += arrow(p, "M 584,200 H 744")
    b += arrow(p, "M 744,296 H 672 Q 664,296 664,288 V 232 Q 664,224 656,224 H 584", "dashed")
    b += label(p, 252, 84, "LSP")
    b += label(p, 252, 180, "CLI")
    b += label(p, 252, 276, "MCP")
    b += label(p, 704, 84, "LIEST", "accent")
    b += label(p, 704, 180, "LÄDT")
    b += label(p, 704, 276, "IMPORT")
    b += node(p, 40, 72, 176, 64, "input", "USER", "Entwickler:in", "VS Code")
    b += node(p, 40, 168, 176, 64, "input", "CI", "CI-Pipeline", "SARIF · Exit-Code")
    b += node(p, 40, 264, 176, 64, "input", "AGENT", "KI-Agent", "schreibt ABAP")
    b += node(p, 376, 152, 208, 96, "focal", "LINTER", "kirigami", "kirigami.toml · Profile")
    b += node(p, 744, 72, 176, 64, "store", "SRC", "abapGit-Repo", "ABAP · CDS · RAP")
    b += node(p, 744, 168, 176, 64, "external", "DEPS", "Abhängigkeiten", "SAP-Standardobjekte")
    b += node(p, 744, 264, 176, 64, "optional", "CFG", "abaplint.json", "vorhandenes Profil")
    b += legend(p, 360, [("focal", "kirigami"), ("input", "Aufrufer"), ("store", "Quellen"),
                         ("external", "Extern"), ("optional", "Einmalig"),
                         ("arrow-accent", "Hauptfluss"), ("arrow-muted", "Aufruf, Zugriff"),
                         ("arrow-dashed", "Import")])
    return b, 960, 420


# --- 2. Bausteine -----------------------------------------------------------

LAYERS = [
    ("L6", "Schnittstellen", "kirigami_cli · kirigami_lsp · kirigami_mcp", False),
    ("L5", "Engine", "kirigami_engine: Konfiguration, Unterdrückung, Fixes, Reporter", False),
    ("L4", "Regeln", "kirigami_rules: eine Datei pro Regel", False),
    ("L3", "Semantik", "kirigami_semantic: Symbole, Typen, Objektbezüge", False),
    ("L2", "Parser", "kirigami_parser: verlustfreier CST für ABAP und CDS", True),
    ("L1", "Syntax-Basis", "abap-syntax: Lexer, Tokens, Diagnosen · auch in origami", False),
]


def bausteine(p):
    b = ""
    top, h, x0, x1 = 64, 56, 120, 920
    n = len(LAYERS)
    bottom = top + n * h
    b += f'      <text x="40" y="{top - 12}" fill="{p["muted"]}" font-size="8" font-family="{MONO}" letter-spacing="0.18em">ABSTRAKTION</text>\n'
    b += f'      <line x1="80" y1="{top}" x2="80" y2="{bottom}" stroke="{ink(p, 0.30)}" stroke-width="1"/>\n'
    b += f'      <polygon points="76,{top} 84,{top} 80,{top - 8}" fill="{p["muted"]}"/>\n'
    for i, (idx, name, sub, focal) in enumerate(LAYERS):
        y = top + i * h
        fill = p["backend"] if i % 2 == 0 else p["paper"]
        b += f'      <rect x="{x0}" y="{y}" width="{x1 - x0}" height="{h}" fill="{fill}"/>\n'
        if focal:
            b += f'      <rect x="{x0}" y="{y}" width="{x1 - x0}" height="{h}" fill="{acc(p, 0.10)}" stroke="{p["accent"]}" stroke-width="1"/>\n'
        elif i < n - 1 and not LAYERS[i + 1][3]:
            b += f'      <line x1="{x0}" y1="{y + h}" x2="{x1}" y2="{y + h}" stroke="{ink(p, 0.12)}" stroke-width="1"/>\n'
        col = p["accent"] if focal else p["muted"]
        wt = ' font-weight="600"' if focal else ""
        b += f'      <text x="{x0 + 20}" y="{y + 32}" fill="{col}" font-size="8" font-family="{MONO}" letter-spacing="0.14em"{wt}>{idx}</text>\n'
        b += f'      <text x="{x0 + 72}" y="{y + 34}" fill="{p["ink"]}" font-size="15" font-weight="600" font-family="{SANS}">{name}</text>\n'
        b += f'      <text x="{x1 - 20}" y="{y + 33}" fill="{col}" font-size="10" font-family="{MONO}" text-anchor="end" letter-spacing="0.04em">{sub}</text>\n'
    b += f'      <line x1="{x0}" y1="{top}" x2="{x1}" y2="{top}" stroke="{ink(p, 0.30)}" stroke-width="1"/>\n'
    b += f'      <line x1="{x0}" y1="{bottom}" x2="{x1}" y2="{bottom}" stroke="{ink(p, 0.30)}" stroke-width="1"/>\n'
    b += f'      <text x="40" y="{bottom + 16}" fill="{p["muted"]}" font-size="8" font-family="{MONO}" letter-spacing="0.18em">BASIS</text>\n'
    b += f'      <text x="{x0}" y="{bottom + 48}" fill="{p["muted"]}" font-size="8" font-family="{MONO}" letter-spacing="0.18em">FOKUS</text>\n'
    b += (f'      <text x="{x0 + 64}" y="{bottom + 48}" fill="{p["muted"]}" font-size="14" font-style="italic" '
          f'font-family="\'Instrument Serif\', serif">Der Parser trägt die meiste Logik. origami nutzt abap-syntax über crates.io (ADR-0001).</text>\n')
    return b, 960, bottom + 72


# --- 3. Ablauf eines Lint-Laufs ---------------------------------------------

STEPS = [
    ("01", "Finden", ["Dateien und kirigami.toml,", "gitignore-Muster"], "search", False),
    ("02", "Lexen und Parsen", ["je Datei, parallel,", "ergibt verlustfreien CST"], "file", False),
    ("03", "Semantik", ["Registry aller Objekte", "plus Abhängigkeiten"], "database", False),
    ("04", "Regeln", ["ein Durchlauf je Baum,", "parallel je Datei"], "bug", True),
    ("05", "Filtern", ["Pragmas, Pseudo-Kommentare", "und Ausschlüsse"], "firewall", False),
    ("06", "Ausgeben", ["Terminal, JSON, SARIF,", "LSP, MCP, Fixes"], "terminal", False),
]


def ablauf(p):
    n = len(STEPS)
    W = 1280
    sw = min(224, 4 * ((W - 160) // (4 * n)))
    sx = (W - n * sw) // 2
    b = ""
    for i, (num, title, desc, icon, focal) in enumerate(STEPS):
        x = sx + i * sw
        cx = x + sw // 2
        fill = acc(p, 0.10) if focal else ink(p, 0.05 if i % 2 == 0 else 0.09)
        b += f'      <rect x="{x}" y="200" width="{sw}" height="48" fill="{fill}"/>\n'
        if focal:
            b += f'      <line x1="{x}" y1="200" x2="{x + sw}" y2="200" stroke="{p["accent"]}" stroke-width="1"/>\n'
            b += f'      <line x1="{x}" y1="248" x2="{x + sw}" y2="248" stroke="{p["accent"]}" stroke-width="1"/>\n'
        col = p["accent"] if focal else p["muted"]
        b += f'      <text x="{cx}" y="124" fill="{col}" font-size="8" font-weight="600" font-family="{MONO}" letter-spacing="0.14em" text-anchor="middle">{num}</text>\n'
        b += f'      <line x1="{cx}" y1="144" x2="{cx}" y2="180" stroke="{p["accent"] if focal else ink(p, 0.30)}" stroke-width="1"/>\n'
        ring = p["accent"] if focal else p["ink"]
        b += f'      <circle cx="{cx}" cy="224" r="36" fill="{p["paper"]}"/>\n'
        b += f'      <circle cx="{cx}" cy="224" r="36" fill="{acc(p, 0.10) if focal else p["paper"]}" stroke="{ring}" stroke-width="1"/>\n'
        b += (f'      <g aria-hidden="true" transform="translate({cx - 12},212)" fill="none" stroke="{ring}" '
              f'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{ICONS[icon]}</g>\n')
        b += f'      <text x="{cx}" y="320" fill="{p["accent"] if focal else p["ink"]}" font-size="12" font-weight="600" font-family="{SANS}" text-anchor="middle">{title}</text>\n'
        for k, line in enumerate(desc):
            b += f'      <text x="{cx}" y="{348 + 20 * k}" fill="{p["muted"]}" font-size="9" font-family="{MONO}" text-anchor="middle">{line}</text>\n'
    b += f'      <line x1="{sx}" y1="424" x2="{sx + n * sw}" y2="424" stroke="{ink(p, 0.12)}" stroke-width="0.8"/>\n'
    b += (f'      <text x="{sx}" y="456" fill="{p["muted"]}" font-size="14" font-style="italic" font-family="\'Instrument Serif\', serif">'
          'Schritte 02 und 04 laufen parallel je Datei; Schritt 03 braucht alle Objekte und wartet auf 02.</text>\n')
    return b, W, 488


DIAGRAMS = [
    ("kontext", "Kontextabgrenzung · arc42 Kap. 3", "kirigami im Systemkontext",
     "Entwicklerinnen, CI-Pipelines und KI-Agenten rufen kirigami auf; kirigami liest ABAP-Quellen aus einem abapGit-Repo, lädt Abhängigkeiten und importiert bei Bedarf eine abaplint.json.",
     kontext),
    ("bausteine", "Bausteinsicht · arc42 Kap. 5", "Bausteine von kirigami",
     "Schichten von kirigami von den Schnittstellen über Engine, Regeln, Semantik und Parser bis zur mit origami geteilten Syntax-Basis.",
     bausteine),
    ("ablauf", "Laufzeitsicht · arc42 Kap. 6", "Ablauf eines Lint-Laufs",
     "Sechs Schritte eines Lint-Laufs von der Dateisuche über Parsen, Semantik, Regeln und Filter bis zur Ausgabe; die Regeln sind der Kern.",
     ablauf),
]


def main():
    for slug, eyebrow, title, desc, fn in DIAGRAMS:
        for skin, suffix in (("light", ""), ("dark", "-dark")):
            p = PALETTE[skin]
            body, w, h = fn(p)
            s = slug + suffix
            (OUT / f"{s}.html").write_text(page(s, eyebrow, title, desc, w, h, body, p), encoding="utf-8")
            print("wrote", f"{s}.html")


if __name__ == "__main__":
    main()
