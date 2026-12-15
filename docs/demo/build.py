#!/usr/bin/env python3
"""Erzeugt docs/assets/check-demo.svg und check-demo-dark.svg.

Lässt kirigami über docs/demo/src laufen und setzt die farbige
Terminalausgabe als animiertes SVG im Stil der Logos (Tokyo Night Day und
Tokyo Night), wie die Review-Demo von origami: Der Befehl wird getippt, die
Ausgabe erscheint Zeile für Zeile, bleibt stehen und läuft in Schleife. Mit
prefers-reduced-motion steht das fertige Bild ohne Animation da.

    cargo build --release -p abap-kirigami
    python3 docs/demo/build.py
"""

import html
import pathlib
import re
import subprocess

DEMO = pathlib.Path(__file__).resolve().parent
ROOT = DEMO.parent.parent
BINARY = ROOT / "target" / "release" / "kirigami"
COMMAND = ["src/"]

THEMES = {
    "check-demo.svg": {
        "bg": "#E1E2E7", "bar": "#D0D5E3", "fg": "#343B58", "dim": "#848CB5",
        "red": "#F52A65", "yellow": "#8C6C3E", "blue": "#2E7DE9", "cyan": "#007197",
        "accent": "#9A4F00", "dots": ["#F52A65", "#8C6C3E", "#587539"],
    },
    "check-demo-dark.svg": {
        "bg": "#1A1B26", "bar": "#16161E", "fg": "#C0CAF5", "dim": "#565F89",
        "red": "#F7768E", "yellow": "#E0AF68", "blue": "#7AA2F7", "cyan": "#7DCFFF",
        "accent": "#FF9E64", "dots": ["#F7768E", "#E0AF68", "#9ECE6A"],
    },
}
ANSI = {"91": "red", "31": "red", "33": "yellow", "93": "yellow",
        "94": "blue", "34": "blue", "96": "cyan", "36": "cyan",
        "95": "accent"}  # 95 nur für das Prompt-Zeichen

CHAR_W, LINE_H, PAD, BAR = 8.4, 20, 24, 36
LOOP = 12.0                      # Sekunden pro Durchlauf
TYPE_START, TYPE_END = 0.4, 1.4  # Tippen des Befehls
OUT_START, OUT_STEP = 1.9, 0.06  # erste Ausgabezeile, Abstand je Zeile
HOLD_END = 97                    # bis hierher (Prozent) bleibt alles stehen
FONT = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace"


DESC = (
    '<title id="t-{theme}">kirigami src/</title>\n'
    '<desc id="d-{theme}">kirigami checks an ABAP class and prints four findings in the style of '
    'rustc: a missing method, the EQ operator, unreachable code after RETURN and the obsolete MOVE, '
    'three of them with a fix.</desc>'
)


def run() -> str:
    out = subprocess.run(
        [str(BINARY), "--color", "always", *COMMAND],
        cwd=DEMO, capture_output=True, text=True, check=False,
    )
    return out.stdout.rstrip("\n")


def segments(line: str):
    """Zerlegt eine Zeile in (Text, Farbe, fett)."""
    color, bold, pos = None, False, 0
    for m in re.finditer(r"\x1b\[([0-9;]*)m", line):
        if m.start() > pos:
            yield line[pos:m.start()], color, bold
        for code in m.group(1).split(";"):
            if code in ("", "0"):
                color, bold = None, False
            elif code == "1":
                bold = True
            elif code in ANSI:
                color = ANSI[code]
        pos = m.end()
    if pos < len(line):
        yield line[pos:], color, bold


def pct(seconds: float) -> str:
    return f"{seconds / LOOP * 100:.2f}%"


def spans(line: str, t: dict) -> str:
    out = []
    for text, color, bold in segments(line):
        attrs = ""
        if color:
            attrs += f' fill="{t[color]}"'
        if bold:
            attrs += ' font-weight="700"'
        out.append(f"<tspan{attrs}>{html.escape(text)}</tspan>")
    return "".join(out)


def svg(lines: list[str], t: dict, theme: str) -> str:
    width = max(len(re.sub(r"\x1b\[[0-9;]*m", "", l)) for l in lines)
    w = round(PAD * 2 + max(width + 2, 72) * CHAR_W)
    h = BAR + PAD + len(lines) * LINE_H + PAD // 2
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" '
        f'role="img" aria-labelledby="t-{theme} d-{theme}">',
        f'<rect width="{w}" height="{h}" rx="10" fill="{t["bg"]}"/>',
        f'<path d="M0 10a10 10 0 0 1 10-10h{w - 20}a10 10 0 0 1 10 10v{BAR - 10}h-{w}z" fill="{t["bar"]}"/>',
    ]
    for i, dot in enumerate(t["dots"]):
        out.append(f'<circle cx="{20 + i * 18}" cy="{BAR / 2}" r="5.5" fill="{dot}"/>')
    out.append(
        f'<text x="{w / 2}" y="{BAR / 2 + 4.5}" text-anchor="middle" fill="{t["dim"]}" '
        f'font-family="{FONT}" font-size="13">kirigami</text>'
    )
    out.append(f'<g font-family="{FONT}" font-size="14" fill="{t["fg"]}">')
    css = []
    # Zeile 0: Prompt und Befehl; der Befehl wird über einen Clip-Pfad getippt.
    y0 = BAR + PAD + 4
    command = "kirigami " + " ".join(COMMAND)
    typed = (len(command) + 1) * CHAR_W
    css.append(f"@keyframes type{{0%,{pct(TYPE_START)}{{width:0}}"
               f"{pct(TYPE_END)},{HOLD_END}%{{width:{typed:.1f}px}}100%{{width:0}}}}")
    css.append(f".cmd{{animation:type {LOOP}s steps({len(command) + 1}) infinite}}")
    out.append(f'<clipPath id="cmd-{theme}"><rect class="cmd" x="{PAD + CHAR_W}" '
               f'y="{y0 - LINE_H + 4}" width="0" height="{LINE_H}"/></clipPath>')
    out.append(f'<text x="{PAD}" y="{y0}" xml:space="preserve" style="white-space:pre">'
               f'{spans(lines[0].split(" ", 1)[0], t)}</text>')
    out.append(f'<text x="{PAD + CHAR_W}" y="{y0}" xml:space="preserve" style="white-space:pre" '
               f'clip-path="url(#cmd-{theme})"> {html.escape(command)}</text>')
    shown = [n for n, line in enumerate(lines) if n > 0 and line]
    for i, n in enumerate(shown):
        start = OUT_START + i * OUT_STEP
        css.append(f"@keyframes l{n}{{0%,{pct(start)}{{opacity:0}}"
                   f"{pct(start + 0.01)},{HOLD_END}%{{opacity:1}}100%{{opacity:0}}}}")
        css.append(f".l{n}{{animation:l{n} {LOOP}s infinite}}")
        y = BAR + PAD + n * LINE_H + 4
        out.append(f'<text class="l{n}" x="{PAD}" y="{y}" xml:space="preserve" '
                   f'style="white-space:pre">{spans(lines[n], t)}</text>')
    reduced = ("@media (prefers-reduced-motion: reduce){"
               f".cmd{{animation:none;width:{typed:.1f}px}}"
               + "".join(f".l{n}{{animation:none}}" for n in shown) + "}")
    out.insert(1, f"<style>{''.join(css)}{reduced}</style>")
    out.insert(1, DESC.format(theme=theme))
    out.append("</g></svg>")
    return "\n".join(out) + "\n"


def main() -> None:
    prompt = f"\x1b[1;95m$\x1b[0m kirigami {' '.join(COMMAND)}"
    lines = [prompt, ""] + run().split("\n")
    for name, theme in THEMES.items():
        key = "dark" if name.endswith("-dark.svg") else "light"
        (ROOT / "docs" / "assets" / name).write_text(svg(lines, theme, key), encoding="utf-8")
        print(f"docs/assets/{name}")


if __name__ == "__main__":
    main()
