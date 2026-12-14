"""Erzeugt die Logo-Dateien von kirigami in docs/assets/.

Die Schwalbe ist aus sechs flachen Facetten gebaut. Jede Kante läuft in einem
Vielfachen von 15°, der Rumpf liegt auf der 45°-Achse, der rechte Flügel und
die rechte Schwanzfeder sind die gespiegelten linken. Zwischen den Facetten
liegt eine Fuge (5 Einheiten hell, 6 dunkel), die kleinen Dateien kommen ohne
Fugen aus.

    pip install shapely fonttools brotli
    python docs/brand/logo.py --font SchibstedGrotesk-ExtraBold.woff2

Die Schrift (Schibsted Grotesk 800, SIL Open Font License) liegt nicht im
Repository; sie kommt von Google Fonts. Es reicht eine Teilmenge mit den
Buchstaben von „kirigami“.
"""

import argparse
import math
import pathlib

from shapely import affinity
from shapely.geometry import Polygon

ASSETS = pathlib.Path(__file__).resolve().parents[1] / "assets"

LIGHT = {"ink": "#343B58", "accent": "#9A4F00", "crease": "#A8AAB6"}
DARK = {"ink": "#C0CAF5", "accent": "#FF9E64", "crease": "#3B4261"}
TILE = "#1A1B26"
NAME = "kirigami"

# --------------------------------------------------------------------- geometry


def pol(base, length, deg):
    a = math.radians(deg)
    return (base[0] + length * math.cos(a), base[1] - length * math.sin(a))


def meet(p, dp, q, dq):
    """Schnittpunkt zweier Strahlen; liefert Punkt und beide Parameter."""
    a1, a2 = math.radians(dp), math.radians(dq)
    d1 = (math.cos(a1), -math.sin(a1))
    d2 = (math.cos(a2), -math.sin(a2))
    den = d1[0] * -d2[1] - d1[1] * -d2[0]
    rx, ry = q[0] - p[0], q[1] - p[1]
    t = (rx * -d2[1] - ry * -d2[0]) / den
    s = (d1[0] * ry - d1[1] * rx) / den
    return (p[0] + t * d1[0], p[1] + t * d1[1]), t, s


def mirror(p, origin, axis):
    x, y = p[0] - origin[0], -(p[1] - origin[1])
    a = math.radians(2 * axis)
    c, s = math.cos(a), math.sin(a)
    return (origin[0] + c * x + s * y, origin[1] - (s * x - c * y))


def swallow():
    """Die sechs Facetten als (Rolle, Polygon), Reihenfolge von hinten nach vorn."""
    axis = 45  # Flugrichtung: nach rechts oben
    body = 180  # Schwanzwurzel bis Kopfspitze
    tail = (0.0, 0.0)  # Schwanzwurzel
    head = pol(tail, body, axis)
    # Rumpf: Drachenviereck, hinten 30°, vorn 15° zur Achse
    shoulder, *_ = meet(tail, axis + 30, head, axis + 180 - 15)
    # Flügel: setzt bei 40 % der Rumpfflanke an, Vorderkante 165°, Hinterkante 150°
    root = (shoulder[0] * 0.4, shoulder[1] * 0.4)
    tip, t, s = meet(shoulder, 165, root, 150)
    assert t > 0 and s > 0
    # Schwanzfeder: 15°-Keil, Kante 195° ab der Wurzel, Gegenkante 210°
    feather_root = pol(tail, 26, axis + 90)
    feather_tip, t, s = meet(tail, 195, feather_root, 210)
    assert t > 0 and s > 0

    def m(p):
        return mirror(p, tail, axis)

    return [
        ("crease", Polygon([shoulder, tip, root])),  # Flügel hinten
        ("ink", Polygon([tail, shoulder, head])),  # Rumpf links
        ("accent", Polygon([tail, head, m(shoulder)])),  # Rumpf rechts
        ("ink", Polygon([m(shoulder), m(root), m(tip)])),  # Flügel vorn
        ("ink", Polygon([tail, feather_root, feather_tip])),  # Schwanz links
        ("crease", Polygon([tail, m(feather_tip), m(feather_root)])),  # Schwanz rechts
    ]


def check_angles(facets):
    for _, p in facets:
        c = list(p.exterior.coords)
        for a, b in zip(c, c[1:]):
            d = math.degrees(math.atan2(-(b[1] - a[1]), b[0] - a[0])) % 15
            assert min(d, 15 - d) < 1e-6, "Kante nicht im 15°-Raster"


def place(facets, box, center=True):
    """Skaliert die Facetten in das Rechteck box = (x, y, w, h), zentriert oder links."""
    minx = min(p.bounds[0] for _, p in facets)
    miny = min(p.bounds[1] for _, p in facets)
    maxx = max(p.bounds[2] for _, p in facets)
    maxy = max(p.bounds[3] for _, p in facets)
    x, y, w, h = box
    s = min(w / (maxx - minx), h / (maxy - miny))
    dx = x + ((w - (maxx - minx) * s) / 2 if center else 0)
    dy = y + (h - (maxy - miny) * s) / 2
    out = []
    for r, p in facets:
        q = affinity.translate(p, -minx, -miny)
        q = affinity.scale(q, s, s, origin=(0, 0))
        out.append((r, affinity.translate(q, dx, dy)))
    return out, (maxx - minx) * s, (maxy - miny) * s


def cut(facets, gap):
    if not gap:
        return facets
    return [(r, p.buffer(-gap / 2, join_style=2, mitre_limit=10)) for r, p in facets]


def polygons(facets, fill, cls=False):
    lines = []
    for r, p in facets:
        pts = " ".join(f"{x:.2f},{y:.2f}" for x, y in list(p.exterior.coords)[:-1])
        paint = f'class="{r}"' if cls else f'fill="{fill[r] if isinstance(fill, dict) else fill}"'
        lines.append(f'  <polygon {paint} points="{pts}"/>' if cls else f'  <polygon points="{pts}" {paint}/>')
    return lines


def doc(view, body):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" role="img" aria-label="{NAME}">\n'
        f"  <title>{NAME}</title>\n" + "\n".join(body) + "\n</svg>\n"
    )


# --------------------------------------------------------------------- wordmark


class Wordmark:
    def __init__(self, font):
        from fontTools.ttLib import TTFont

        f = TTFont(font)
        self.glyphs = f.getGlyphSet()
        self.cmap = f.getBestCmap()
        self.upm = f["head"].unitsPerEm

    def path(self, size, x0, baseline, track=-0.02):
        from fontTools.pens.svgPathPen import SVGPathPen
        from fontTools.pens.transformPen import TransformPen

        pen = SVGPathPen(self.glyphs, lambda v: f"{v:.2f}")
        x = x0
        for ch in NAME:
            g = self.glyphs[self.cmap[ord(ch)]]
            g.draw(TransformPen(pen, (size / self.upm, 0, 0, -size / self.upm, x, baseline)))
            x += g.width * size / self.upm + track * size
        return pen.getCommands(), x - track * size - x0


# --------------------------------------------------------------------- files


def build(font):
    facets = swallow()
    check_angles(facets)
    files = {}

    def mark(pal, gap, margin, cls=False):
        f, _, _ = place(facets, (margin, margin, 256 - 2 * margin, 256 - 2 * margin))
        return polygons(cut(f, gap), pal, cls)

    files["logo.svg"] = doc("0 0 256 256", mark(LIGHT, 5, 16))
    files["logo-dark.svg"] = doc("0 0 256 256", mark(DARK, 6, 16))
    files["logo-small.svg"] = doc("0 0 256 256", mark(LIGHT, 0, 6))
    files["logo-small-dark.svg"] = doc("0 0 256 256", mark(DARK, 0, 6))
    files["logo-mono.svg"] = doc("0 0 256 256", mark(LIGHT["ink"], 5, 16))
    files["logo-white.svg"] = doc("0 0 256 256", mark("#FFFFFF", 6, 16))
    tile = [f'  <rect width="256" height="256" rx="48" fill="{TILE}"/>'] + mark(DARK, 6, 19)
    files["logo-tile.svg"] = doc("0 0 256 256", tile)
    files["_touch.svg"] = doc("0 0 256 256", [f'  <rect width="256" height="256" fill="{TILE}"/>'] + mark(DARK, 6, 19))
    style = (
        "  <style>"
        + "".join(f".{r}{{fill:{c}}}" for r, c in LIGHT.items())
        + "@media (prefers-color-scheme: dark){"
        + "".join(f".{r}{{fill:{c}}}" for r, c in DARK.items())
        + "}</style>"
    )
    files["favicon.svg"] = doc("0 0 256 256", [style] + mark(None, 0, 6, cls=True))

    word = Wordmark(font)
    # Schriftgröße wie bei origami: Oberkante des i-Punkts 155,8 Einheiten über
    # der Grundlinie, Grundlinie bei 213,76, die Unterlänge des g endet am Rand
    from fontTools.pens.boundsPen import BoundsPen

    bp = BoundsPen(word.glyphs)
    word.glyphs[word.cmap[ord("i")]].draw(bp)
    size = 155.8 * word.upm / bp.bounds[3]
    baseline = 213.76
    for suffix, pal, gap in (("", LIGHT, 5), ("-dark", DARK, 6)):
        f, w, h = place(facets, (0, 0, 10_000, 256), center=False)
        f = cut(f, gap)
        x0 = w + 256 / 3
        d, tw = word.path(size, x0, baseline)
        body = polygons(f, pal) + [f'  <path d="{d}" fill="{pal["ink"]}"/>']
        files[f"logo-lockup{suffix}.svg"] = doc(f"0 0 {x0 + tw:.0f} 256", body)

        d, tw = word.path(size, 0, baseline)
        files[f"logo-wordmark{suffix}.svg"] = doc(f"0 0 {tw:.0f} 256", [f'  <path d="{d}" fill="{pal["ink"]}"/>'])

        # gestapelt: Marke oben, Wortmarke darunter, gleich breit
        f, w, h = place(facets, (0, 0, 256, 256))
        f = cut(f, gap)
        ws = size * w / tw * 0.98
        k = ws / size
        top = 256 + 256 / 6  # Abstand zwischen Marke und Wortmarke
        d, _ = word.path(ws, (w - tw * k) / 2, top + 155.8 * k)
        body = polygons(f, pal) + [f'  <path d="{d}" fill="{pal["ink"]}"/>']
        files[f"logo-lockup-stacked{suffix}.svg"] = doc(f"0 0 {w:.0f} {top + (256 - baseline + 155.8) * k:.0f}", body)
    return files


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--font", required=True, help="Schibsted Grotesk 800 (ttf, otf, woff, woff2)")
    ap.add_argument("--out", default=str(ASSETS))
    args = ap.parse_args()
    out = pathlib.Path(args.out)
    for name, text in build(args.font).items():
        (out / name).write_text(text, encoding="utf-8")
        print(out / name)
