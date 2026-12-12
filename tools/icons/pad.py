"""Ludwig Pad icons, drawn by the same sketched pen as the Ludwig command icons. Writes apps/pad/icons.js.

usage: python3 tools/icons/pad.py

A Ludwig Pad tool that does what a Ludwig command does shows that command's icon (ludwig.COMMANDS). The rest
are drawn here on the same 24-unit grid: instruments lie tip down-left, the part that marks takes the colour."""
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sketch  # noqa: E402
from ludwig import BLUE, CLAY, COMMANDS, INK, OCHRE, OLIVE  # noqa: E402

OUT = os.path.join(HERE, "..", "..", "apps", "pad", "icons.js")
GRAPHITE, MUTED = "#4F5358", "#66696F"
KEY, SMALL = 1.55, 1.9  # pen width for icons near 28 px and near 20 px (draft 3)
BOX = (1.2, 22.8)  # the drawing's bounds fill this span of the 24-unit grid
ACT = ' stroke="#A84A2C"'
TAG = re.compile(r"<(path|rect|circle|ellipse)\b([^>]*?)/?>")


def at(s, o):
    """The point s along an instrument lying from (3, 21) up to the right, o across it."""
    k = 1 / math.sqrt(2)
    return (3 + (s + o) * k, 21 - (s - o) * k)


def poly(*pts, close=True):
    d = "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts)
    return d + ("Z" if close else "")


def band(s0, s1, w0, w1=None):
    """The outline of an instrument's part from s0 to s1, half-width w0 tapering to w1."""
    w1 = w0 if w1 is None else w1
    return poly(at(s0, -w0), at(s1, -w1), at(s1, w1), at(s0, w0))


def pencil(coloured):
    """A pencil: cone, lead, body (hatched in its colour when coloured), end."""
    body = f'<path d="{band(5, 19, 2.4)}"{ACT if coloured else ""}{" fill=\"currentColor\"" if coloured else ""}/>'
    return (
        f'<path d="{poly(at(5, -2.4), at(0, 0), at(5, 2.4), close=False)}"/>'
        f'<path d="{poly(at(0, 0), at(1.9, -0.9), at(1.9, 0.9))}"{ACT} fill="currentColor"/>'
        + body
        + f'<path d="{poly(at(19, -2.4), at(21.5, -2.4), at(21.5, 2.4), at(19, 2.4), close=False)}"/>'
    )


BLOB = "M4 8 L11 3.5 L20 6 L20.5 15 L14 20.5 L5 18 Z"
SQUARE = '<rect x="4" y="4" width="16" height="16"/>'

# name -> (drawing, colour); a name in SHARED draws the Ludwig command instead.
DRAWN = {
    "free": (
        '<path d="M3 19C5 11 8 6 10 8C12 10 7 17 10 18C13 19 15 8 18 8C20 8 19.5 12 21 12.5"/>'
        f'<circle cx="21" cy="12.5" r="1.6"{ACT} fill="currentColor"/>',
        OCHRE,
    ),
    "pencil": (pencil(False), GRAPHITE),
    "red": (pencil(True), CLAY),
    "ochre": (pencil(True), OCHRE),
    "pen": (
        f'<path d="{poly(at(4, -1.9), at(0.4, -0.3), at(0.4, 0.3), at(4, 1.9), close=False)}"/>'
        f'<path d="{poly(at(0, 0), at(1.2, -0.6), at(1.2, 0.6))}"{ACT} fill="currentColor"/>'
        f'<path d="{band(4, 21, 1.9)}"/>'
        f'<path d="{poly(at(8, -1.9), at(8, 1.9), close=False)}"/>'
        f'<path d="{poly(at(21, -1.9), at(21, -3.2), at(14, -3.2), close=False)}"{ACT}/>',
        BLUE,
    ),
    "ink": (
        f'<path d="{poly(at(0, 0), at(3.2, 0), close=False)}"{ACT}/>'
        f'<path d="{band(3.2, 6.5, 0.7, 2.3)}"/>'
        f'<path d="{band(6.5, 21, 2.3)}"/>'
        f'<path d="{poly(at(9.5, -2.3), at(9.5, 2.3), close=False)}"/>'
        f'<path d="{poly(at(11, -2.3), at(11, 2.3), close=False)}"/>',
        INK,
    ),
    "brush": (
        f'<path d="{poly(at(5.5, -1.7), at(2.5, -1.4), at(0, 0), at(2.5, 1.4), at(5.5, 1.7))}"{ACT} fill="currentColor"/>'
        f'<path d="{band(5.5, 9, 1.7, 1.5)}"/>'
        f'<path d="{band(9, 22, 1.2, 0.7)}"/>',
        INK,
    ),
    "marker": (
        f'<path d="{poly(at(0, -1.6), at(0, 0.5), at(3, 2), at(3, -2))}"{ACT} fill="currentColor"/>'
        f'<path d="{band(3, 6, 2.2)}"/>'
        f'<path d="{band(6, 20, 3.1)}"/>',
        MUTED,
    ),
    "liner": (f'<path d="{BLOB}"/><path d="{BLOB}"{ACT} fill="currentColor" data-only="fill"/>', CLAY),
    "wash": (f'<path d="{BLOB}"/><path d="{BLOB}"{ACT} fill="wash" data-only="fill"/>', CLAY),
    "tone": (f'<path d="{BLOB}"/><path d="{BLOB}"{ACT} fill="dots" data-only="fill"/>', CLAY),
    "trace": ('<rect x="3" y="3" width="13" height="15"/><rect x="8" y="7" width="13" height="14" fill="wash"/>', INK),
    "paper": ('<rect x="5" y="3" width="14" height="18"/><path d="M8 8h8M8 12h8M8 16h5"/>', INK),
    # Select and arrange: the pointer over a dashed pick.
    "select": (
        '<path d="M3 9V3h6M21 9V3h-6M3 15v6h6" data-dash="2.4 1.8"/>'
        f'<path d="M10 9 L10 21.5 L13.2 18.6 L15.4 22.8 L17.6 21.7 L15.4 17.5 L19.6 17.2 Z"{ACT} fill="currentColor"/>',
        OLIVE,
    ),
    # Notes: a lettered T, a sticky note with its corner turned.
    "text": ('<path d="M5 7.5V4h14v3.5M12 4v16.5M8.5 20.5h7"/>' f'<path d="M18 14v7"{ACT}/>', OCHRE),
    "sticky": (
        '<path d="M4 4h16v10.5L14.5 20H4Z" fill="wash"/><path d="M14.5 20v-5.5H20"/>'
        f'<path d="M7.5 9h9M7.5 13h5"{ACT}/>',
        OCHRE,
    ),
    # Measure: a dimension line with its slashed ends, the figure above it.
    "measure": (
        '<path d="M3 15.5h18M3 19.5V11M21 19.5V11M1.5 17.5l3-4M19.5 17.5l3-4"/>' f'<path d="M8.5 9h7"{ACT}/>',
        BLUE,
    ),
    # The drafting instruments. The edge a line is drawn along is the acting part.
    "rule": (
        '<rect x="2" y="7" width="20" height="9" fill="wash"/><rect x="2" y="7" width="20" height="9"/>'
        '<path d="M5 16v-3M8 16v-1.8M11 16v-3M14 16v-1.8M17 16v-3M20 16v-1.8"/>' f'<path d="M2 16h20"{ACT}/>',
        BLUE,
    ),
    "square45": (
        '<path d="M3 21H21L3 3Z"/><path d="M7 17.5h7.4L7 10.1Z"/>' f'<path d="M3 3 21 21"{ACT}/>',
        BLUE,
    ),
    "square60": (
        '<path d="M5 21.5H16L5 2.5Z"/><path d="M8.2 18.3h3.6L8.2 12.1Z"/>' f'<path d="M5 2.5 16 21.5"{ACT}/>',
        BLUE,
    ),
    "head": (
        '<circle cx="7" cy="17" r="4.6"/><circle cx="7" cy="17" r="1.4" fill="currentColor"/>'
        '<path d="M11.4 15.4H22v4.2H11.4M8.6 12.6V2H4.4v10.4"/>' f'<path d="M11.6 15.4H22M8.6 2v10.4"{ACT}/>',
        BLUE,
    ),
    "protractor": (
        '<path d="M2 18C2 12.5 6.5 8 12 8C17.5 8 22 12.5 22 18Z"/><path d="M7 18C7 15.2 9.2 13 12 13C14.8 13 17 15.2 17 18"/>'
        '<path d="M12 8v2.2M5 11l1.5 1.5M19 11l-1.5 1.5M2.8 14.4l2 .7M21.2 14.4l-2 .7"/>'
        f'<path d="M12 18v-2.6M9.6 18h4.8"{ACT}/>',
        BLUE,
    ),
    "template": (
        '<rect x="2" y="5" width="20" height="14" fill="wash"/><rect x="2" y="5" width="20" height="14"/>'
        '<rect x="12.5" y="7.5" width="6" height="5"/><ellipse cx="9" cy="15.6" rx="4" ry="1.7"/>'
        '<circle cx="18" cy="15.8" r="1.3"/>' f'<circle cx="7.2" cy="9.8" r="2.6"{ACT}/>',
        BLUE,
    ),
    "compass": (
        '<circle cx="12" cy="5" r="2"/><path d="M12 3V1M10.9 6.7 6 21.5M13.1 6.7 16.4 17"/>'
        f'<path d="M16.4 17 18 21.5M3 21.5C8 23.6 16 23.6 21 21.5"{ACT}/>',
        BLUE,
    ),
    "straight": (
        '<path d="M3 19H12" data-dash="2 1.6"/><path d="M8.6 19C8.6 17.8 8.2 16.8 7.6 16.1"/>'
        f'<path d="M3 19 21 7"{ACT}/><circle cx="3" cy="19" r="1.3" fill="currentColor"/>',
        BLUE,
    ),
    # The layers: sheets of paper lying one over the other, the top one lit.
    "layers": (
        '<path d="M3 16l9 5 9-5"/><path d="M3 12l9 5 9-5"/>' f'<path d="M12 3 21 8 12 13 3 8Z" fill="wash"{ACT}/>',
        INK,
    ),
    # Calibrate: a card held to the screen, a ruler's ticks along its edge.
    "calibrate": (
        '<rect x="3" y="5" width="18" height="12"/><path d="M6 9.5h5"/>' f'<path d="M3 21h18M6 21v-2.5M9 21v-1.5M12 21v-2.5M15 21v-1.5M18 21v-2.5"{ACT}/>',
        BLUE,
    ),
    # The rail's own keys: the book on file, zoom.
    "book": (
        '<path d="M5 19.5V5C5 3.8 5.8 3 7 3H19V17.5H7C5.8 17.5 5 18.3 5 19.5C5 20.7 5.8 21.5 7 21.5H19"/>'
        f'<path d="M9 7.5h6"{ACT}/>',
        INK,
    ),
    "zoom_in": ('<circle cx="10" cy="10" r="6.5"/><path d="M15 15l6 6"/>' f'<path d="M7 10h6M10 7v6"{ACT}/>', BLUE),
    "zoom_out": ('<circle cx="10" cy="10" r="6.5"/><path d="M15 15l6 6"/>' f'<path d="M7 10h6"{ACT}/>', BLUE),
    # The layer rows' keys.
    "eye": (
        '<path d="M2 12C5 7 8.5 5.5 12 5.5C15.5 5.5 19 7 22 12C19 17 15.5 18.5 12 18.5C8.5 18.5 5 17 2 12Z"/>'
        '<circle cx="12" cy="12" r="3" fill="currentColor"/>',
        INK,
    ),
    "lock": ('<rect x="5" y="11" width="14" height="10"/><path d="M8 11V8C8 3 16 3 16 8V11"/>', INK),
    "up": ('<path d="M12 20V5M6 11l6-6 6 6"/>', INK),
    "down": ('<path d="M12 4v15M6 13l6 6 6-6"/>', INK),
    "remove": ('<path d="M6 6l12 12M18 6 6 18"/>', CLAY),
    # Line styles, as the context bar offers them.
    "solid": ('<path d="M2 12h20"/>', INK),
    "dashed": ('<path d="M2 12h20" data-dash="5 3"/>', INK),
    "dotted": ('<path d="M2 12h20" data-dash="0 3.8"/>', INK),
    "dash_dot": ('<path d="M2 12h20" data-dash="6.5 2.6 0 2.6"/>', INK),
    # Nib sizes: one wave each, the pen scaled (a straight diagonal in a round key reads as a prohibition sign).
    "fine": ('<path d="M3 14C6 7 9 7 12 12C15 17 18 17 21 10" data-w="0.55"/>', INK),
    "medium": ('<path d="M3 14C6 7 9 7 12 12C15 17 18 17 21 10" data-w="1.15"/>', INK),
    "bold": ('<path d="M3 14C6 7 9 7 12 12C15 17 18 17 21 10" data-w="2.3"/>', INK),
    # Fill patterns.
    "p_solid": (SQUARE.replace("/>", ' fill="wash"/>'), INK),
    "p_lines45": (SQUARE.replace("/>", ' fill="currentColor"/>'), INK),
    "p_cross": (
        SQUARE.replace("/>", ' fill="currentColor"/>') + '<path d="M8 4 20 16M12 4l8 8M4 8l12 12M4 12l8 8M16 4l4 4M4 16l4 4"/>',
        INK,
    ),
    "p_lines0": (SQUARE + '<path d="M4 8h16M4 12h16M4 16h16"/>', INK),
    "p_grid": (SQUARE + '<path d="M4 9.3h16M4 14.6h16M9.3 4v16M14.6 4v16"/>', INK),
    "p_dash45": (SQUARE + '<path d="M4 12 12 4M4 20 20 4M12 20l8-8" data-dash="2.6 1.6"/>', INK),
    "p_dots": (SQUARE.replace("/>", ' fill="dots"/>'), INK),
}

# Pad tool id -> the Ludwig command it shares an icon with.
SHARED = {
    "hand": "pan",
    "polyline": "polyline",
    "eraser": "delete",
    "undo": "undo",
    "redo": "redo",
    "home": "zoom fit",
    "open": "import",
    "save": "export",
}

# Ids drawn at both weights (the tool keys); the rest only at the small weight.
TOOLS = ["select", "hand", "free", "polyline", "pencil", "pen", "ink", "brush", "eraser", "red", "ochre", "marker"]
TOOLS += ["liner", "wash", "tone", "text", "sticky", "measure"]
TOOLS += ["rule", "square45", "square60", "head", "protractor", "template", "compass", "straight"]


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


def draw(name, w):
    """The icon's SVG body: its paths in drawing order, grouped by paint."""
    seed, svg, colour = source(name)
    body, paint = [], None
    for d, fill, opacity in PATH.findall(sketch.sketch(svg, seed, INK, colour, w, BOX)):
        if paint != (fill, opacity):
            body.append(("</g>" if paint else "") + f'<g fill="{fill}" fill-opacity="{opacity}">')
            paint = (fill, opacity)
        body.append(f'<path d="{compact(d)}"/>')
    return "".join(body) + ("</g>" if paint else "")


def main():
    names = TOOLS + [n for n in list(SHARED) + list(DRAWN) if n not in TOOLS]
    key = {n: draw(n, KEY) for n in TOOLS}
    small = {n: draw(n, SMALL) for n in names}
    js = [
        "// Generated by tools/icons/pad.py: do not edit. Sketched icons on a 24-unit grid, drawn with the pen",
        "// of the Ludwig command icons; a tool that matches a Ludwig command shows that command's icon.",
        "",
        "const KEY = {",
        *(f"  {n!r}: {v!r}," for n, v in key.items()),
        "};",
        "const SMALL = {",
        *(f"  {n!r}: {v!r}," for n, v in small.items()),
        "};",
        "",
        "/** An icon as SVG markup, `px` wide; the heavier small cut below 26 px. */",
        "export function icon(id, px) {",
        "  const body = (px >= 26 && KEY[id]) || SMALL[id] || '';",
        "  return `<svg width=\"${px}\" height=\"${px}\" viewBox=\"-1 -1 26 26\" aria-hidden=\"true\">${body}</svg>`;",
        "}",
        "",
    ]
    with open(OUT, "w") as f:
        f.write("\n".join(js))
    print(f"{OUT}: {os.path.getsize(OUT)} bytes, {len(key)} key icons, {len(small)} small")


if __name__ == "__main__":
    main()
