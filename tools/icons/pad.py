"""Ludwig Pad icons, drawn by the same sketched pen as the Ludwig command icons. Writes apps/pad/icons.js.

usage: python3 -I tools/icons/pad.py [--sheet OUT.svg]

A Ludwig Pad tool that does what a Ludwig command does shows that command's icon (ludwig.COMMANDS). The rest
are drawn from `drawn.py`, on the same 24-unit grid.

Draft 4 fits every icon to its face: the smallest circle round its ink reaches FACE of a round key's radius
(or, for a square tile, its ink reaches TILE of the half side), so each icon is as large as the outline allows.
The pen is a fixed fraction of the face, so every key draws the same line whatever the icon's own scale.
`--sheet` also writes a contact sheet of both fits with their keylines, for review."""
import math
import os
import random
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sketch  # noqa: E402
from drawn import ACT, DRAWN, SHARED, TOOLS  # noqa: E402
from ludwig import COMMANDS, INK  # noqa: E402

OUT = os.path.join(HERE, "..", "..", "apps", "pad", "icons.js")
KEY, SMALL = 0.062, 0.074  # pen width as a fraction of the face: group keys, every other key and row (draft 4)
FACE, TILE = 0.80, 0.92  # how far the ink reaches: of a round face's radius, of a square tile's half side
SECTION = 0.74  # a material's square on its key: of the half side, so the square's own edge reads (N5a board)
BOX = (1.2, 22.8)  # the drawing's bounds fill this span of the 24-unit grid before the fit
TAG = re.compile(r"<(path|rect|circle|ellipse)\b([^>]*?)/?>")


def prepare(svg, act, fill, colour):
    """Mark acting parts with the action stroke and filled parts with currentColor, by part index (draft 3)."""
    out = []
    for i, m in enumerate(TAG.finditer(svg)):
        kind, attrs = m.group(1), m.group(2)
        acting = i in act or ACT.strip() in attrs
        attrs = attrs.replace(ACT.strip(), "").replace('stroke-width="2"', "")
        if acting and colour != INK:
            attrs += ACT
        if i in fill and 'fill="currentColor"' not in attrs:
            attrs += ' fill="currentColor"'
        out.append(f"<{kind}{attrs}/>")
    return "".join(out)


def source(name):
    """(seed name, prepared drawing, colour) for a pad tool id."""
    if name in SHARED:
        cmd = SHARED[name]
        svg, colour, act, fill = COMMANDS[cmd]
        return cmd, prepare(svg, act, fill, colour), colour
    svg, colour = DRAWN[name]
    return name, prepare(svg, [], [], colour), colour


PATH = re.compile(r'<path d="([^"]*)" fill="([^"]*)" fill-opacity="([^"]*)"/>')
NUMBER = re.compile(r"-?\d+(?:\.\d+)?")
DOT = re.compile(r"M(-?[\d.]+) (-?[\d.]+)a([\d.]+)")


def num(v):
    """A number at 0.1 units, written short: 0.5 as .5, -0.5 as -.5, 2.0 as 2."""
    t = f"{round(v, 1):.1f}".rstrip("0").rstrip(".")
    t = t.replace("0.", ".", 1) if t.startswith(("0.", "-0.")) else t
    return "0" if t in ("", "-", "-0") else t


def compact(d):
    """A polygon path (M x y L x y ... Z) as relative moves at 0.1 units; arcs (dots) are kept as written."""
    if "a" in d:
        return re.sub(r"\d+\.\d+", lambda m: num(float(m.group())), d)
    v = [float(t) for t in NUMBER.findall(d)]
    pts = list(zip(v[0::2], v[1::2]))
    x, y = round(pts[0][0], 1), round(pts[0][1], 1)
    out = [f"M{num(x)} {num(y)}l"]
    for px, py in pts[1:]:
        px, py = round(px, 1), round(py, 1)
        for c in (num(px - x), num(py - y)):
            out.append(c if c.startswith("-") or out[-1].endswith("l") else " " + c)
        x, y = px, py
    return "".join(out) + "z"


def ink(raw):
    """Every point the sketched paths cover: polygon corners, and eight points round each dot."""
    pts = []
    for d, _, _ in PATH.findall(raw):
        m = DOT.match(d)
        if m and "a" in d:
            x0, y, r = (float(g) for g in m.groups())
            pts += [(x0 + r + r * math.cos(k * math.pi / 4), y + r * math.sin(k * math.pi / 4)) for k in range(8)]
        else:
            v = [float(t) for t in NUMBER.findall(d)]
            pts += list(zip(v[0::2], v[1::2]))
    return pts


def circle(a, b, c=None):
    """The circle through two points (as a diameter) or three; None for three in a line."""
    if c is None:
        return ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), math.dist(a, b) / 2
    d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]))
    if abs(d) < 1e-12:
        return None
    sa, sb, sc = (a[0] ** 2 + a[1] ** 2), (b[0] ** 2 + b[1] ** 2), (c[0] ** 2 + c[1] ** 2)
    x = (sa * (b[1] - c[1]) + sb * (c[1] - a[1]) + sc * (a[1] - b[1])) / d
    y = (sa * (c[0] - b[0]) + sb * (a[0] - c[0]) + sc * (b[0] - a[0])) / d
    return (x, y), math.dist((x, y), a)


def enclosing(pts):
    """The smallest circle holding every point (randomised incremental; expected linear time)."""
    p = pts[:]
    random.Random(1).shuffle(p)
    c, r = p[0], 0.0
    for i in range(1, len(p)):
        if math.dist(p[i], c) <= r + 1e-9:
            continue
        c, r = p[i], 0.0
        for j in range(i):
            if math.dist(p[j], c) <= r + 1e-9:
                continue
            c, r = circle(p[i], p[j])
            for k in range(j):
                if math.dist(p[k], c) > r + 1e-9:
                    c, r = circle(p[i], p[j], p[k]) or max(
                        (circle(u, v) for u, v in ((p[i], p[j]), (p[i], p[k]), (p[j], p[k]))), key=lambda t: t[1]
                    )
    return c, r


def fit(name, pen, shape="round"):
    """(viewBox (x, y, side), raw paths) of the icon fitted to a round key, a square tile or, for a material, a
    square key (`section`). The pen is `pen` of the face's width on screen, so it is drawn at pen × side units; the
    side depends a little on the pen, so a few rounds settle both."""
    seed, svg, colour = source(name)
    reach = {"round": FACE, "square": TILE, "section": SECTION}[shape]
    side = 24 / reach
    for _ in range(4):
        raw = sketch.sketch(svg, seed, INK, colour, pen * side, BOX)
        pts = ink(raw)
        if shape == "round":
            (cx, cy), r = enclosing(pts)
            half = r / FACE
        else:
            xs, ys = [x for x, _ in pts], [y for _, y in pts]
            cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
            half = max(max(xs) - min(xs), max(ys) - min(ys)) / 2 / reach
        drawn, side = side, 2 * half
    # The pen was drawn for the side before the last; past 2% the weights would visibly differ between keys.
    assert abs(drawn - side) < 0.02 * side, f"{name}: the fit did not settle ({drawn:.2f} vs {side:.2f})"
    return (cx - half, cy - half, side), raw


def body(raw):
    """The icon's SVG body: its paths in drawing order, grouped by paint."""
    out, paint = [], None
    for d, fill, opacity in PATH.findall(raw):
        if paint != (fill, opacity):
            out.append(("</g>" if paint else "") + f'<g fill="{fill}" fill-opacity="{opacity}">')
            paint = (fill, opacity)
        out.append(f'<path d="{compact(d)}"/>')
    return "".join(out) + ("</g>" if paint else "")


def entry(name, pen):
    """The icons.js entry: [viewBox, body] fitted to a round face, a material's to its square."""
    (x, y, side), raw = fit(name, pen, "section" if name.startswith("m_") else "round")
    return [f"{num(x)} {num(y)} {num(side)}", body(raw)]


def sheet(names, out):
    """A contact sheet: each icon in a round key at the rail's two sizes and a small key, then in a square tile;
    the keylines (FACE circle, TILE square) drawn faint over them."""
    cell, rows = 150, []
    for i, n in enumerate(names):
        x0, y0 = (i % 3) * cell * 1.9, (i // 3) * cell
        parts = [f'<text x="{x0 + 4}" y="{y0 + 12}" font-size="10" font-family="sans-serif" fill="#555">{n}</text>']
        for j, (d, pen, shape) in enumerate(((37, KEY, "round"), (51, KEY, "round"), (27, SMALL, "round"), (44, KEY, "square"))):
            (vx, vy, vs), raw = fit(n, pen, shape)
            cx, cy = x0 + 30 + j * 62, y0 + 60
            face = (f'<circle cx="{cx}" cy="{cy}" r="{d / 2}" fill="#F1EEE6" stroke="#9AA0A8" stroke-width="2.5"/>'
                    f'<circle cx="{cx}" cy="{cy}" r="{d / 2 * FACE}" fill="none" stroke="#3266C4" stroke-opacity=".35" stroke-width=".6"/>'
                    if shape == "round" else
                    f'<rect x="{cx - d / 2}" y="{cy - d / 2}" width="{d}" height="{d}" rx="6" fill="#F1EEE6" stroke="#9AA0A8"/>'
                    f'<rect x="{cx - d / 2 * TILE}" y="{cy - d / 2 * TILE}" width="{d * TILE}" height="{d * TILE}" fill="none" stroke="#3266C4" stroke-opacity=".35" stroke-width=".6"/>')
            parts.append(face + f'<svg x="{cx - d / 2}" y="{cy - d / 2}" width="{d}" height="{d}" viewBox="{vx:.2f} {vy:.2f} {vs:.2f} {vs:.2f}">{body(raw)}</svg>')
        rows.append("".join(parts))
    w, h = 3 * cell * 1.9, ((len(names) + 2) // 3) * cell
    with open(out, "w") as f:
        f.write(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0f}" height="{h:.0f}" viewBox="0 0 {w:.0f} {h:.0f}">'
                f'<rect width="100%" height="100%" fill="#F6F5F1"/>{"".join(rows)}</svg>')
    print(f"{out}: {len(names)} icons")


def main():
    names = TOOLS + [n for n in list(SHARED) + list(DRAWN) if n not in TOOLS]
    if "--sheet" in sys.argv:
        sheet(names, sys.argv[sys.argv.index("--sheet") + 1])
    key = {n: entry(n, KEY) for n in TOOLS}
    small = {n: entry(n, SMALL) for n in names}
    js = [
        "// Generated by tools/icons/pad.py: do not edit. Sketched icons on a 24-unit grid, drawn with the pen of the",
        "// Ludwig command icons; a tool that matches a Ludwig command shows that command's icon. Each entry is",
        "// [viewBox, body]: the icon fitted to a round face (a material's to its square), its pen a fixed share of the",
        "// face (draft 4).",
        "",
        "const KEY = {",
        *(f"  {n!r}: {v!r}," for n, v in key.items()),
        "};",
        "const SMALL = {",
        *(f"  {n!r}: {v!r}," for n, v in small.items()),
        "};",
        "",
        "const svg = ([box, body], size) => `<svg ${size} viewBox=\"${box} ${box.split(' ')[2]}\" aria-hidden=\"true\">${body}</svg>`;",
        "",
        "/** An icon that fills the key's face (index.html sizes `svg.fit` inside the rim); `big` takes the group key's cut. */",
        "export function keyIcon(id, big = false) {",
        "  const cut = (big && KEY[id]) || SMALL[id];",
        "  return cut ? svg(cut, 'class=\"fit\"') : '';",
        "}",
        "",
        "/** An icon `px` wide, for panel rows and buttons. */",
        "export function icon(id, px) {",
        "  const cut = (px >= 26 && KEY[id]) || SMALL[id];",
        "  return cut ? svg(cut, `width=\"${px}\" height=\"${px}\"`) : '';",
        "}",
        "",
    ]
    with open(OUT, "w") as f:
        f.write("\n".join(js))
    print(f"{OUT}: {os.path.getsize(OUT)} bytes, {len(key)} key icons, {len(small)} small")


if __name__ == "__main__":
    main()
