#!/usr/bin/env python3
"""Erzeugt docs/assets/check-demo.svg und check-demo-dark.svg.

Lässt kirigami über docs/demo/src laufen und setzt die farbige
Terminalausgabe als SVG im Stil der Logos (Tokyo Night Day und Tokyo Night).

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
FONT = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace"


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


def svg(lines: list[str], t: dict) -> str:
    width = max(len(re.sub(r"\x1b\[[0-9;]*m", "", l)) for l in lines)
    w = round(PAD * 2 + max(width + 2, 72) * CHAR_W)
    h = BAR + PAD + len(lines) * LINE_H + PAD // 2
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">',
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
    for n, line in enumerate(lines):
        y = BAR + PAD + n * LINE_H + 4
        spans = []
        for text, color, bold in segments(line):
            attrs = ""
            if color:
                attrs += f' fill="{t[color]}"'
            if bold:
                attrs += ' font-weight="700"'
            spans.append(f"<tspan{attrs}>{html.escape(text)}</tspan>")
        out.append(f'<text x="{PAD}" y="{y}" xml:space="preserve" style="white-space:pre">{"".join(spans)}</text>')
    out.append("</g></svg>")
    return "\n".join(out) + "\n"


def main() -> None:
    prompt = f"\x1b[1;95m$\x1b[0m kirigami {' '.join(COMMAND)}"
    lines = [prompt, ""] + run().split("\n")
    for name, theme in THEMES.items():
        (ROOT / "docs" / "assets" / name).write_text(svg(lines, theme), encoding="utf-8")
        print(f"docs/assets/{name}")


if __name__ == "__main__":
    main()
