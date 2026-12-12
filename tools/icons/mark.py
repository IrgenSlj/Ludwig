"""The column mark: the one source of its geometry and colour rule. Writes the tab icon into both apps.

usage: python3 -I tools/icons/mark.py [--check] [--svg FORM INK [GROUND] OUT.svg]

The mark is a built-up cruciform column in section, traced from the owner's drawing (design canvas, board
"Column mark, retraced"): four steel angles (L), the sheet cladding round them (CLAD), the Ts that carry it (T)
and a cover strip over each tip joint (STRIP). Coordinates are in a 242-unit square centred on the column.

Colour (DECISIONS "The mark: never black"): red by default, blue sometimes, white on dark grounds, never black.
`allowed` holds that rule; every form this script draws passes it, so no ink or badge outside it is ever written.
Large and alone the cross has no ground; beside the name it is the badge, first; after the name it is small, the
angles alone in red or a red badge with the angles in white. The tab icon is that small badge.

With no option the tab icon in apps/pad/index.html and apps/web/index.html, and the pad's file key mark, are
rewritten; --check exits 1 if any differs. --svg writes one form for review."""
import os
import re
import sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
PAGES = [os.path.join(ROOT, "apps", p, "index.html") for p in ("pad", "web")]

RED, BLUE, WHITE = "#C4401F", "#2B4C8C", "#FFFFFF"
H = 121  # half side of the badge: a 12.5-unit margin round the cover strips
R = 37  # the badge's corner radius

L = [
    "M4.5,-4.5 L89.5,-4.5 L89.5,-12.5 A4,4 0 0 0 85.5,-16.5 L28.5,-16.5 A12,12 0 0 1 16.5,-28.5 L16.5,-85.5 A4,4 0 0 0 12.5,-89.5 L4.5,-89.5 Z",
    "M4.5,4.5 L4.5,89.5 L12.5,89.5 A4,4 0 0 0 16.5,85.5 L16.5,28.5 A12,12 0 0 1 28.5,16.5 L85.5,16.5 A4,4 0 0 0 89.5,12.5 L89.5,4.5 Z",
    "M-4.5,4.5 L-89.5,4.5 L-89.5,12.5 A4,4 0 0 0 -85.5,16.5 L-28.5,16.5 A12,12 0 0 1 -16.5,28.5 L-16.5,85.5 A4,4 0 0 0 -12.5,89.5 L-4.5,89.5 Z",
    "M-4.5,-4.5 L-4.5,-89.5 L-12.5,-89.5 A4,4 0 0 0 -16.5,-85.5 L-16.5,-28.5 A12,12 0 0 1 -28.5,-16.5 L-85.5,-16.5 A4,4 0 0 0 -89.5,-12.5 L-89.5,-4.5 Z",
]
T = [
    "M-4.5,-33 L4.5,-33 L4.5,-92 A1.5,1.5 0 0 1 6,-93.5 L17.5,-93.5 A0.5,0.5 0 0 0 18,-94 L18,-100.5 A0.5,0.5 0 0 0 17.5,-101 L-17.5,-101 A0.5,0.5 0 0 0 -18,-100.5 L-18,-94 A0.5,0.5 0 0 0 -17.5,-93.5 L-6,-93.5 A1.5,1.5 0 0 1 -4.5,-92 Z",
    "M33,-4.5 L33,4.5 L92,4.5 A1.5,1.5 0 0 1 93.5,6 L93.5,17.5 A0.5,0.5 0 0 0 94,18 L100.5,18 A0.5,0.5 0 0 0 101,17.5 L101,-17.5 A0.5,0.5 0 0 0 100.5,-18 L94,-18 A0.5,0.5 0 0 0 93.5,-17.5 L93.5,-6 A1.5,1.5 0 0 1 92,-4.5 Z",
    "M4.5,33 L-4.5,33 L-4.5,92 A1.5,1.5 0 0 1 -6,93.5 L-17.5,93.5 A0.5,0.5 0 0 0 -18,94 L-18,100.5 A0.5,0.5 0 0 0 -17.5,101 L17.5,101 A0.5,0.5 0 0 0 18,100.5 L18,94 A0.5,0.5 0 0 0 17.5,93.5 L6,93.5 A1.5,1.5 0 0 1 4.5,92 Z",
    "M-33,4.5 L-33,-4.5 L-92,-4.5 A1.5,1.5 0 0 1 -93.5,-6 L-93.5,-17.5 A0.5,0.5 0 0 0 -94,-18 L-100.5,-18 A0.5,0.5 0 0 0 -101,-17.5 L-101,17.5 A0.5,0.5 0 0 0 -100.5,18 L-94,18 A0.5,0.5 0 0 0 -93.5,17.5 L-93.5,6 A1.5,1.5 0 0 1 -92,4.5 Z",
]
CLAD = [
    "M4.5,-102 L18.5,-102 A4.5,4.5 0 0 1 23,-97.5 L23,-27 A4,4 0 0 0 27,-23 L97.5,-23 A4.5,4.5 0 0 1 102,-18.5 L102,-4.5",
    "M102,4.5 L102,18.5 A4.5,4.5 0 0 1 97.5,23 L27,23 A4,4 0 0 0 23,27 L23,97.5 A4.5,4.5 0 0 1 18.5,102 L4.5,102",
    "M-4.5,102 L-18.5,102 A4.5,4.5 0 0 1 -23,97.5 L-23,27 A4,4 0 0 0 -27,23 L-97.5,23 A4.5,4.5 0 0 1 -102,18.5 L-102,4.5",
    "M-102,-4.5 L-102,-18.5 A4.5,4.5 0 0 1 -97.5,-23 L-27,-23 A4,4 0 0 0 -23,-27 L-23,-97.5 A4.5,4.5 0 0 1 -18.5,-102 L-4.5,-102",
]
STRIP = [
    "M-17.75,-104.5 L17.75,-104.5 L17.75,-108.5 L-17.75,-108.5 Z",
    "M104.5,-17.75 L104.5,17.75 L108.5,17.75 L108.5,-17.75 Z",
    "M17.75,104.5 L-17.75,104.5 L-17.75,108.5 L17.75,108.5 Z",
    "M-104.5,17.75 L-104.5,-17.75 L-108.5,-17.75 L-108.5,17.75 Z",
]
OUTLINE = ("M-23,-97.5 A4.5,4.5 0 0 1 -18.5,-102 L18.5,-102 A4.5,4.5 0 0 1 23,-97.5 L23,-27 A4,4 0 0 0 27,-23 "
           "L97.5,-23 A4.5,4.5 0 0 1 102,-18.5 L102,18.5 A4.5,4.5 0 0 1 97.5,23 L27,23 A4,4 0 0 0 23,27 L23,97.5 "
           "A4.5,4.5 0 0 1 18.5,102 L-18.5,102 A4.5,4.5 0 0 1 -23,97.5 L-23,27 A4,4 0 0 0 -27,23 L-97.5,23 "
           "A4.5,4.5 0 0 1 -102,18.5 L-102,-18.5 A4.5,4.5 0 0 1 -97.5,-23 L-27,-23 A4,4 0 0 0 -23,-27 Z")
SOLID = ("M-24.5,-97.5 A6,6 0 0 1 -18.5,-103.5 L18.5,-103.5 A6,6 0 0 1 24.5,-97.5 L24.5,-27 A2.5,2.5 0 0 0 27,-24.5 "
         "L97.5,-24.5 A6,6 0 0 1 103.5,-18.5 L103.5,18.5 A6,6 0 0 1 97.5,24.5 L27,24.5 A2.5,2.5 0 0 0 24.5,27 "
         "L24.5,97.5 A6,6 0 0 1 18.5,103.5 L-18.5,103.5 A6,6 0 0 1 -24.5,97.5 L-24.5,27 A2.5,2.5 0 0 0 -27,24.5 "
         "L-97.5,24.5 A6,6 0 0 1 -103.5,18.5 L-103.5,-18.5 A6,6 0 0 1 -97.5,-24.5 L-27,-24.5 A2.5,2.5 0 0 0 -24.5,-27 Z")
FORMS = ("full", "lc", "l", "lt", "c", "s")  # full section; angles and cladding; angles; angles and Ts; cladding; solid


def norm(c):
    """A colour as #RRGGBB in capitals."""
    c = c.upper()
    return "#" + "".join(ch * 2 for ch in c[1:]) if len(c) == 4 else c


def allowed(ink, ground=None):
    """Why this ink on this badge breaks the colour rule, or None: the mark is red, blue or white, its badge red or
    blue, never the same as the mark, never black (L17)."""
    ink, ground = norm(ink), ground and norm(ground)
    if ink not in (RED, BLUE, WHITE):
        return f"the mark is red {RED}, blue {BLUE} or white, never {ink}"
    if ground is not None and ground not in (RED, BLUE):
        return f"a badge is red or blue, never {ground}"
    if ground == ink:
        return "the mark and its badge differ"
    return None


def paths(ds):
    return "".join(f"<path d='{d}'/>" for d in ds)


def ts(ink, uid):
    """The Ts, each a unit short at its edge (a mask), so they read apart from the angles on any ground."""
    box = f"x='-{H}' y='-{H}' width='{2 * H}' height='{2 * H}'"
    return (f"<defs><mask id='{uid}' maskUnits='userSpaceOnUse' {box}><rect {box} fill='#fff'/>"
            f"<g fill='none' stroke='#000' stroke-width='2'>{paths(T)}</g></mask></defs>"
            f"<g fill='{ink}' mask='url(#{uid})'>{paths(T)}</g>")


def body(form, ink, uid="m", line=3):
    """One form's drawing; `line` is the cladding's width (3 large; heavier where the mark is drawn small)."""
    clad = f"<g fill='none' stroke='{ink}' stroke-width='{line}'>{paths(CLAD)}</g>"
    outline = f"<path d='{OUTLINE}' fill='none' stroke='{ink}' stroke-width='{line}'/>"
    angles = f"<g fill='{ink}'>{paths(L)}</g>"
    return {
        "full": lambda: ts(ink, uid) + f"<g fill='{ink}'>{paths(L + STRIP)}</g>" + clad,
        "lc": lambda: angles + outline,
        "l": lambda: angles,
        "lt": lambda: ts(ink, uid) + angles,
        "c": lambda: outline,
        "s": lambda: f"<path d='{SOLID}' fill='{ink}'/>",
    }[form]()


def svg(form, ink, ground=None, uid="m", line=3):
    why = allowed(ink, ground)
    if why:
        sys.exit(f"mark.py: {why}")
    badge = f"<rect x='-{H}' y='-{H}' width='{2 * H}' height='{2 * H}' rx='{R}' fill='{ground}'/>" if ground else ""
    return (f"<svg xmlns='http://www.w3.org/2000/svg' viewBox='-{H} -{H} {2 * H} {2 * H}'>"
            f"{badge}{body(form, ink, uid, line)}</svg>")


def tab_icon():
    """The small form as a badge: the angles in white on red. Its line in each page, with the comment above it."""
    uri = svg("l", "#fff", RED).replace("<", "%3C").replace(">", "%3E").replace("#", "%23")
    return ('<!-- Tab icon: the column mark small, a red badge with the angles in white (DECISIONS "The mark"). -->\n'
            f'<link rel="icon" href="data:image/svg+xml,{uri}">')


KEY_LINE = 6  # the cladding's width on the file key, about 1.3 CSS px there, so it holds beside the angles


def key_mark():
    """The file key's face in the pad: the mark alone in red, the angles and the cladding (form 2, L16)."""
    face = svg("lc", RED, line=KEY_LINE).replace("<svg ", "<svg aria-hidden='true' ")
    return ('<!-- File key: the column mark alone in red, angles and cladding (DECISIONS "The mark"). -->\n'
            f'<template id="mark">{face}</template>')


ICON = re.compile(r'<!-- Tab icon:[^\n]*-->\n<link rel="icon" href="data:image/svg\+xml,[^"]*">')
KEY = re.compile(r'<!-- File key:[^\n]*-->\n<template id="mark">.*?</template>')
# Each managed snippet, and the pages that carry it.
SNIPPETS = [(ICON, tab_icon, PAGES), (KEY, key_mark, PAGES[:1])]


def main():
    if "--svg" in sys.argv:
        args = sys.argv[sys.argv.index("--svg") + 1:]
        form, ink, out = args[0], args[1], args[-1]
        ground = args[2] if len(args) == 4 else None
        with open(out, "w") as f:
            f.write(svg(form, ink, ground))
        return 0
    stale = []
    for pattern, make, pages in SNIPPETS:
        want = make()
        for page in pages:
            with open(page) as f:
                text = f.read()
            found = pattern.findall(text)
            if len(found) != 1:
                sys.exit(f"{page}: expected one {pattern.pattern[5:14]!r} snippet, found {len(found)}")
            if found[0] != want:
                stale.append(page)
                if "--check" not in sys.argv:
                    with open(page, "w") as f:
                        f.write(text.replace(found[0], want))
    if stale and "--check" in sys.argv:
        print("mark out of date (run python3 -I tools/icons/mark.py):", *stale, sep="\n  ")
        return 1
    print("marks", "checked" if "--check" in sys.argv else "written", *PAGES, sep="\n  ")
    return 0


if __name__ == "__main__":
    sys.exit(main())
