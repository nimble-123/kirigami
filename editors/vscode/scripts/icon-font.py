"""Builds images/kirigami-icons.woff, the icon font with the kirigami logo
for the status bar (`$(kirigami-logo)`, package.json `contributes.icons`).

The glyph is docs/assets/logo-mono.svg: six polygons in a 256 x 256 box.
Run from editors/vscode after the logo changes:

    pip install fonttools
    python3 scripts/icon-font.py
"""

import re
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

HERE = Path(__file__).resolve().parent
SVG = HERE.parent.parent.parent / "docs" / "assets" / "logo-mono.svg"
OUT = HERE.parent / "images" / "kirigami-icons.woff"
CODEPOINT = 0xE001  # package.json: "fontCharacter": "\\E001"
EM = 256


def polygons(svg: str) -> list[list[tuple[float, float]]]:
    result = []
    for points in re.findall(r'points="([^"]+)"', svg):
        pts = [tuple(float(v) for v in p.split(",")) for p in points.split()]
        # SVG y points down, font y points up
        pts = [(x, EM - y) for x, y in pts]
        area = sum(
            x0 * y1 - x1 * y0 for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1])
        )
        if area > 0:  # TrueType outer contours run clockwise
            pts.reverse()
        result.append(pts)
    return result


def main() -> None:
    pen = TTGlyphPen(None)
    for poly in polygons(SVG.read_text()):
        pen.moveTo(tuple(round(v) for v in poly[0]))
        for p in poly[1:]:
            pen.lineTo(tuple(round(v) for v in p))
        pen.closePath()
    logo = pen.glyph()
    empty = TTGlyphPen(None).glyph()

    fb = FontBuilder(EM, isTTF=True)
    fb.setupGlyphOrder([".notdef", "kirigami-logo"])
    fb.setupCharacterMap({CODEPOINT: "kirigami-logo"})
    fb.setupGlyf({".notdef": empty, "kirigami-logo": logo})
    fb.setupHorizontalMetrics({".notdef": (EM, 0), "kirigami-logo": (EM, 0)})
    fb.setupHorizontalHeader(ascent=EM, descent=0)
    fb.setupNameTable({"familyName": "kirigami-icons", "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=EM, sTypoDescender=0, usWinAscent=EM, usWinDescent=0)
    fb.setupPost()
    fb.font.flavor = "woff"
    fb.save(OUT)
    print(f"wrote {OUT.relative_to(HERE.parent)}")


if __name__ == "__main__":
    main()
