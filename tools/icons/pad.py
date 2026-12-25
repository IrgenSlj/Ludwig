"""Ludwig Pad icons, drawn by the same sketched pen as the Ludwig command icons. Writes apps/pad/icons.js.

usage: python3 -I tools/icons/pad.py [--sheet OUT.svg]

A Ludwig Pad tool that does what a Ludwig command does shows that command's icon (ludwig.COMMANDS). The rest
are drawn here on the same 24-unit grid: instruments lie tip down-left, the part that marks takes the colour.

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
from ludwig import BLUE, CLAY, COMMANDS, INK, OCHRE, OLIVE, ZOOM_CORNERS  # noqa: E402

OUT = os.path.join(HERE, "..", "..", "apps", "pad", "icons.js")
GRAPHITE, MUTED = "#4F5358", "#66696F"
KEY, SMALL = 0.062, 0.074  # pen width as a fraction of the face: group keys, every other key and row (draft 4)
FACE, TILE = 0.80, 0.92  # how far the ink reaches: of a round face's radius, of a square tile's half side
SECTION = 0.74  # a material's square on its key: of the half side, so the square's own edge reads (N5a board)
BOX = (1.2, 22.8)  # the drawing's bounds fill this span of the 24-unit grid before the fit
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


def pencil():
    """A pencil: cone, lead, body, end. One pencil for every colour: the colour is a value."""
    return (
        f'<path d="{poly(at(5, -2.4), at(0, 0), at(5, 2.4), close=False)}"/>'
        f'<path d="{poly(at(0, 0), at(1.9, -0.9), at(1.9, 0.9))}"{ACT} fill="currentColor"/>'
        f'<path d="{band(5, 19, 2.4)}"/>'
        f'<path d="{poly(at(19, -2.4), at(21.5, -2.4), at(21.5, 2.4), at(19, 2.4), close=False)}"/>'
    )


# A struck line the erasers cut: its two pieces, either side of the gap.
# The cut is off the ring's centre, so the circle never reads as a prohibition sign.
HATCHED = (
    '<path d="M3 6H17V20H3Z" data-w="0.6"/>'
    f'<path d="M3 11 8 6M3 16.5 13.5 6M5 20 17 8M10.5 20 17 13.5"{ACT}/>'
)
STRUCK = '<path d="M1.5 17C3.5 15.2 5.4 14.3 7.3 14.2"/><path d="M16.7 14.2C18.6 14.1 20.5 13.4 22.5 11.6"/>'
SQUARE = '<rect x="4" y="4" width="16" height="16"/>'

# name -> (drawing, colour); a name in SHARED draws the Ludwig command instead.
DRAWN = {
    "mirror": ('<path d="M12 3v18M9 7l-6 10h6z"/>' + f'<path d="M15 7l6 10h-6z"{ACT}/>', BLUE),
    "scale": ('<path d="M3 13h8v8H3z"/>' + f'<path d="M3 10V3h18v18h-7M13 11l5-5M14 6h4v4"{ACT}/>', BLUE),
    "rotate": ('<path d="M5 10a8 8 0 1 1 3 9"/>' + f'<path d="M3 5l2 5 5-2"{ACT}/>', BLUE),
    "move": ('<path d="M4 13h7v7H4z"/>' + f'<path d="M12 12 20 4M14.5 4H20v5.5"{ACT}/>', BLUE),
    "array": ('<path d="M3 13h8v8H3z"/>' + f'<path d="M3 3h7v7H3zM14 3h7v7h-7zM14 14h7v7h-7z"{ACT}/>', BLUE),
    "copy": ('<path d="M3 9h11v12H3z"/>' + f'<path d="M9 6V3h12v12h-4"{ACT}/>', BLUE),
    "free": (
        '<path d="M3 19C5 11 8 6 10 8C12 10 7 17 10 18C13 19 15 8 18 8C20 8 19.5 12 21 12.5"/>'
        f'<circle cx="21" cy="12.5" r="2"{ACT} fill="currentColor"/>',
        OCHRE,
    ),
    "pencil": (pencil(), GRAPHITE),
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
    # Hatch: a section hatch, 45-degree lines in a thin dashed boundary (H7).
    "hatch": (
        '<path d="M4 4H20V20H4Z" data-dash="2.2 1.5" data-w="0.6"/>'
        f'<path d="M4 9 9 4M4 14.5 14.5 4M4 20 20 4M9.5 20 20 9.5M15 20 20 15"{ACT}/>',
        CLAY,
    ),
    # The hatch command's sweeping ways (H8): a hatched region under the circle's ring, or under a dashed window.
    "circle_hatch": (
        HATCHED + '<circle cx="16" cy="8.5" r="5.5" data-w="0.6"/>',
        CLAY,
    ),
    "window_hatch": (HATCHED + '<path d="M9.5 3H21.5V14H9.5Z" data-dash="2.2 1.5" data-w="0.6"/>', CLAY),
    # The eraser's ways (B18): the circle's ring, the window's frame, each over the line it cut.
    "circle_eraser": (STRUCK + f'<circle cx="12" cy="10.4" r="6"{ACT}/>', OLIVE),
    "window_eraser": (STRUCK + f'<path d="M7.3 4H16.7V18.5H7.3Z" data-dash="2.4 1.6"{ACT}/>', OLIVE),
    "trace": ('<rect x="3" y="3" width="13" height="15"/><rect x="8" y="7" width="13" height="14" fill="wash"/>', INK),
    "figure": ('<path d="M4 4h16v16H4z"/><path d="M8.5 8h7v8.5h-7z"/>', INK),
    "paper": ('<rect x="5" y="3" width="14" height="18"/><path d="M8 8h8M8 12h8M8 16h5"/>', INK),
    # Select and arrange: the pointer over a dashed pick.
    "select": (
        '<path d="M3 9V3h6M21 9V3h-6M3 15v6h6" data-dash="2.4 1.8"/>'
        f'<path d="M10 9 L10 21.5 L13.2 18.6 L15.4 22.8 L17.6 21.7 L15.4 17.5 L19.6 17.2 Z"{ACT} fill="currentColor"/>',
        OLIVE,
    ),
    # Match properties: a pipette, the drop it took at its tip (H6).
    "match": (
        '<path d="M14 6.4 17.2 3.2C18.3 2.1 20 2.1 21 3.2 22 4.2 22 5.9 20.9 7L17.6 10.2Z" fill="currentColor"/>'
        '<path d="M12.4 4.8 19.2 11.6M15.4 8.4 6.6 17.2C5.8 18 5.4 18.8 5.4 19.6"/>'
        f'<path d="M3.6 21.4C3.6 20.6 4.1 19.9 4.6 19.2 5.1 19.9 5.6 20.6 5.6 21.4 5.6 22 5.1 22.4 4.6 22.4 4.1 22.4 3.6 22 3.6 21.4Z" fill="currentColor"{ACT}/>',
        OLIVE,
    ),
    # Notes: a lettered T, a sticky note with its corner turned.
    "text": ('<path d="M5 7.5V4h14v3.5M12 4v16.5M8.5 20.5h7"/>' f'<path d="M18 14v7"{ACT}/>', OCHRE),
    "sticky": (
        '<path d="M4 4h16v10.5L14.5 20H4Z" fill="wash"/><path d="M14.5 20v-5.5H20"/>'
        f'<path d="M7.5 9h9M7.5 13h5"{ACT}/>',
        OCHRE,
    ),
    # Dimension: a dimension line with its slashed ends, the figure above it.
    "dimension": (
        '<path d="M3 15.5h18M3 19.5V11M21 19.5V11M1.5 17.5l3-4M19.5 17.5l3-4"/>' f'<path d="M8.5 9h7"{ACT}/>',
        OCHRE,
    ),
    # Leader: the words over their line, an arrow to the thing. Level mark: a triangle on its level, the height above it.
    "leader": ('<path d="M4 20 11.5 9.5H21M4 20l.6-4.6M4 20l4.3-1.8"/>' f'<path d="M13 5.5h7"{ACT}/>', OCHRE),
    "level_mark": ('<path d="M2.5 19h19M8 19 3.5 11.5h17M8 19l4.5-7.5"/>' f'<path d="M14 7h6M17 4v6"{ACT}/>', OCHRE),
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
        '<circle cx="7" cy="17" r="4.6"/><circle cx="7" cy="17" r="1.8" fill="currentColor"/>'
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
    # Round glasses: two rims on an arched bridge; a rim draws its circle.
    "glasses": (
        '<circle cx="6.1" cy="14" r="4.7"/>' f'<circle cx="17.9" cy="14" r="4.7"{ACT}/>'
        '<path d="M10.6 12.4Q12 10.9 13.4 12.4"/>',
        BLUE,
    ),
    # A cocktail glass from above: the rim that draws, the drink, an olive on a pick leaning out over the rim.
    "cocktail": (
        f'<circle cx="12" cy="12" r="9.6"{ACT}/><path d="M5 12a7 7 0 1 0 14 0a7 7 0 1 0-14 0Z" fill="wash" data-only="fill"/>'
        '<path d="M14.6 15.2 4.8 4"/><circle cx="4.2" cy="3.3" r="1"/>'
        '<ellipse cx="13.8" cy="14.3" rx="2.8" ry="2.2" fill="currentColor"/>',
        BLUE,
    ),
    # The layers: sheets of paper lying one over the other, the top one lit.
    "layers": (
        '<path d="M3 16l9 5 9-5"/><path d="M3 12l9 5 9-5"/>' f'<path d="M12 3 21 8 12 13 3 8Z" fill="wash"{ACT}/>',
        INK,
    ),
    # The command line: the sign it waits with, and the place where one types.
    "command_line": (f'<path d="M4 5.5l7.5 6.5L4 18.5"/><path d="M13 19h8"{ACT}/>', INK),
    # The AI window: an old desktop computer, its screen lit, and the keyboard before it.
    "ai": (
        '<path d="M5.5 2.5H18.5C19.3 2.5 20 3.2 20 4V13.5C20 14.3 19.3 15 18.5 15H5.5C4.7 15 4 14.3 4 13.5V4C4 3.2 4.7 2.5 5.5 2.5Z"/>'
        f'<path d="M7 5.2H17V11.5H7Z" fill="wash"{ACT}/>' '<path d="M14.5 13.3h2.5"/><path d="M4.8 17.8H19.2L21.5 21.8H2.5Z"/><path d="M7 19.9h10"/>',
        INK,
    ),
    # The properties window: a tag on its string, and what is written on it.
    "properties": (
        '<path d="M3 11.5V4C3 3.4 3.4 3 4 3H11.5L21 12.5 12.5 21Z"/>' f'<circle cx="7.3" cy="7.3" r="1.5"{ACT}/>' f'<path d="M10.5 13.2l4-4M13 15.7l3.4-3.4"{ACT}/>',
        INK,
    ),
    # Choose by: a funnel, what is dropped in and the one that is left.
    "choose": (
        '<path d="M3 4.5H21L14 13V20.5L10 18V13Z"/>' f'<path d="M6.5 7.8h11"{ACT}/>',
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
    # The file key's rows: settings, an image of the view; and the close key a host gives the pad.
    "settings": (
        '<path d="M19.1 10.6 21.5 10.8 21.5 13.2 19.1 13.4 18 16 19.6 17.9 17.9 19.6 16 18 13.4 19.1 13.2 21.5 '
        '10.8 21.5 10.6 19.1 8 18 6.1 19.6 4.4 17.9 6 16 4.9 13.4 2.5 13.2 2.5 10.8 4.9 10.6 6 8 4.4 6.1 6.1 4.4 '
        '8 6 10.6 4.9 10.8 2.5 13.2 2.5 13.4 4.9 16 6 17.9 4.4 19.6 6.1 18 8Z"/>' f'<circle cx="12" cy="12" r="3"{ACT}/>',
        INK,
    ),
    "image": (
        '<rect x="3" y="5" width="18" height="14"/><path d="M3 16.5l5-5 4.5 4.5 3-3 5.5 5.5"/>'
        f'<circle cx="16" cy="9.2" r="1.7"{ACT}/>',
        INK,
    ),
    "close": ('<path d="M6 6l12 12M18 6 6 18"/>', INK),
    # The value keys' swap: fill and outline trade colours (H10).
    "swap": (
        '<path d="M7 17V11C7 8.8 8.8 7 11 7H16.4"/>'
        '<path d="M16 4.2 20.2 7 16 9.8z" fill="currentColor"/><path d="M4.2 16.6 7 20.8 9.8 16.6z" fill="currentColor"/>',
        INK,
    ),
    "fit": (
        ZOOM_CORNERS + f'<path d="M12 5.8l5.5 3.2v6L12 18.2 6.5 15V9zM6.5 9l5.5 3.2L17.5 9M12 12.2v6"{ACT}/>',
        BLUE,
    ),
    "arc": (
        '<path d="M4.5 17C5.5 7 15 3.5 20 9"/>'
        f'<circle cx="4.5" cy="17" r="1.25"{ACT} fill="currentColor"/><circle cx="20" cy="9" r="1.25"{ACT} fill="currentColor"/>',
        BLUE,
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
    "up": ('<path d="M12 20V9.4"/><path d="M8.6 9.4 12 4.2l3.4 5.2z" fill="currentColor"/>', INK),
    "down": ('<path d="M12 4v10.6"/><path d="M8.6 14.6l3.4 5.2 3.4-5.2z" fill="currentColor"/>', INK),
    "remove": ('<path d="M6 6l12 12M18 6 6 18"/>', CLAY),
    # Line styles, as the context bar offers them.
    "solid": ('<path d="M2 12h20"/>', INK),
    "dashed": ('<path d="M2 12h20" data-dash="5 3"/>', INK),
    "dotted": ('<path d="M2 12h20" data-dash="0 3.8"/>', INK),
    "dash_dot": ('<path d="M2 12h20" data-dash="6.5 2.6 0 2.6"/>', INK),
    # Fill patterns.
    "p_solid": (SQUARE.replace("/>", ' fill="wash"/>'), INK),
    "p_lines45": (SQUARE.replace("/>", ' fill="currentColor"/>'), INK),
    "p_cross": (
        SQUARE.replace("/>", ' fill="currentColor"/>') + '<path d="M8 4 20 16M12 4l8 8M4 8l12 12M4 12l8 8M16 4l4 4M4 16l4 4" data-w="0.5"/>',
        INK,
    ),
    "p_lines0": (SQUARE + '<path d="M4 8h16M4 12h16M4 16h16"/>', INK),
    "p_grid": (SQUARE + '<path d="M4 9.3h16M4 14.6h16M9.3 4v16M14.6 4v16"/>', INK),
    "p_dash45": (SQUARE + '<path d="M4 12 12 4M4 20 20 4M12 20l8-8" data-dash="2.6 1.6"/>', INK),
    "p_dots": (SQUARE.replace("/>", ' fill="dots"/>'), INK),
    # Design's drawing tools (N6): the shape, its picks in the accent.
    "rectangle": (
        '<path d="M3 6h18v12H3z"/>'
        f'<circle cx="3" cy="18" r="1.25"{ACT} fill="currentColor"/><circle cx="21" cy="6" r="1.25"{ACT} fill="currentColor"/>',
        OCHRE,
    ),
    "polygon": ('<path d="M12 3l8.6 6.2-3.3 10.3H6.7L3.4 9.2z"/>' f'<path d="M12 12 12 3"{ACT}/>', OCHRE),
    # A line without end: it leaves the tile both ways, its point in the accent.
    "construction_line": ('<path d="M2 20 22 4" data-dash="4.2 1.8"/>' f'<circle cx="12" cy="12" r="1.7"{ACT} fill="currentColor"/>', INK),
    "circle": ('<circle cx="12" cy="12" r="8.5"/>' f'<path d="M12 12l6-6"{ACT}/><circle cx="12" cy="12" r="1.25"{ACT} fill="currentColor"/>', OCHRE),
    # An ellipse with its two axes in the accent; a curve through its points.
    "ellipse": ('<ellipse cx="12" cy="12" rx="10" ry="6"/>' f'<path d="M12 12h10M12 12V6"{ACT}/><circle cx="12" cy="12" r="1.25"{ACT} fill="currentColor"/>', OCHRE),
    "grid": ('<path d="M8.5 7.5V22M17.5 7.5V22M3 12.5h19M3 18.5h19"/>' f'<circle cx="8.5" cy="4.6" r="2.7"{ACT}/><circle cx="17.5" cy="4.6" r="2.7"{ACT}/>', INK),
    "smooth_curve": (
        '<path d="M3 17C5 8 8.5 5.5 11 10.5C13.5 15.5 16.5 20 21 8"/>'
        f'<circle cx="3" cy="17" r="1.25"{ACT} fill="currentColor"/><circle cx="11" cy="10.5" r="1.25"{ACT} fill="currentColor"/><circle cx="21" cy="8" r="1.25"{ACT} fill="currentColor"/>',
        BLUE,
    ),
    # Design's modify tools (board "Modes"): the edge they work to, the part they change in the accent.
    "trim": ('<path d="M15 3v18"/><path d="M3 12h12"/>' f'<path d="M18 9.5l4 5M22 9.5l-4 5"{ACT}/>', BLUE),
    "extend": ('<path d="M20 3v18"/><path d="M3 12h7"/>' f'<path d="M10 12h10M16 8.5l4 3.5-4 3.5"{ACT}/>', BLUE),
    # A line with its two ends drawn apart; two lines that meet at a point; a line with its even parts marked across it.
    "break": ('<path d="M2 12h7M15 12h7"/>' f'<path d="M9 7.5v9M15 7.5v9"{ACT}/>', BLUE),
    "join": ('<path d="M3 19 11.4 7.6M12.6 7.6 21 19"/>' f'<circle cx="12" cy="6.4" r="2.2"{ACT} fill="currentColor"/>', BLUE),
    "equal_parts": ('<path d="M2 12h20"/>' f'<path d="M2 8v8M8.7 9v6M15.3 9v6M22 8v8"{ACT}/>', BLUE),
    # A window over the corners that go, and which way; two points put on two others, turned.
    "stretch": ('<path d="M3 6h9M3 18h9"/>' f'<path d="M12 6h6v12h-6" data-dash="1.8 1.5"{ACT}/>' f'<path d="M15 12h7M19.5 9l3 3-3 3"{ACT}/>', BLUE),
    "align": ('<path d="M3 21h18"/>' f'<path d="M5 14 16 5l3.8 4.6L8.8 18.6z"{ACT}/><circle cx="5" cy="21" r="1.4"{ACT} fill="currentColor"/><circle cx="19" cy="21" r="1.4"{ACT} fill="currentColor"/>', BLUE),
    # Two papers, the upper one torn along its side; scissors open on a line.
    "cut_paper": ('<path d="M3 3h11v13H3z" fill="wash"/><path d="M3 3h11v13H3z"/>' f'<path d="M9 8h12l-1 2.6 1.4 2.2-1.6 2.4 1.5 2.4L20 21H9z"{ACT}/>', BLUE),
    "scissors": ('<circle cx="5.4" cy="6" r="3"/><circle cx="5.4" cy="18" r="3"/><path d="M8 7.8 21 17M8 16.2 21 7"/>' f'<path d="M14.5 12h7.5" data-dash="1.8 1.5"{ACT}/>', BLUE),
    # A screen in its frame with the squeegee across it, the ink behind it.
    "screen_print": ('<path d="M3 3h18v18H3z"/><path d="M6 6h12v12H6z"/>' f'<path d="M6 6h12v6H6z"{ACT} fill="wash"/><path d="M4.6 12h14.8v2.6H4.6z"{ACT} fill="currentColor"/>', BLUE),
    # The head over the sheet, its beam, and the line it has cut.
    "laser": ('<path d="M3 4.5h18"/><path d="M8.5 2.5h7v6.5h-7z"/><path d="M10 9l1.4 3h1.2l1.4-3"/>' f'<path d="M12 12v5.5"{ACT}/><path d="M3 18.5h9"{ACT}/>' '<path d="M15 18.5h1.5M19 18.5h1.5"/>', CLAY),
    # A bent tube with its glow; lamps on a tape.
    "neon": ('<path d="M4 20V9a4 4 0 0 1 8 0v6a4 4 0 0 0 8 0V4"/>' f'<path d="M8 2.2V.9M3.2 4.2 2.2 3.2M16 21.8v1.3M20.8 19.8l1 1"{ACT}/>', BLUE),
    "leds": ('<path d="M2 9h20v6H2z" fill="wash"/><path d="M2 9h20v6H2z"/>' f'<circle cx="6" cy="12" r="1.3"{ACT} fill="currentColor"/><circle cx="12" cy="12" r="1.3"{ACT} fill="currentColor"/><circle cx="18" cy="12" r="1.3"{ACT} fill="currentColor"/><path d="M6 5.6V3.4M12 5.6V3.4M18 5.6V3.4"{ACT}/>', BLUE),
    # A sheet in the roller over the machine, its keys in the accent.
    "typewriter": ('<path d="M7 9V2h10v7"/><path d="M2 9h20" /><path d="M5 9 3 20h18L19 9z" fill="wash"/><path d="M5 9 3 20h18L19 9z"/>' f'<path d="M9 5h6M7.4 13h.1M10.4 13h.1M13.5 13h.1M16.5 13h.1M8 16.8h8"{ACT}/>', BLUE),
    # Two shapes that overlap, the outline round both in the accent.
    "combine": ('<path d="M9.5 9.5h5v5h-5z" data-dash="1.6 1.4"/>' f'<path d="M3 3h11.5v6.5H21V21H9.5v-6.5H3z"{ACT}/>', BLUE),
    "fillet": ('<path d="M4 3v8M13 20h8"/>' f'<path d="M4 11a9 9 0 0 0 9 9"{ACT}/>', BLUE),
    "chamfer": ('<path d="M4 3v9M12 20h9"/>' f'<path d="M4 12l8 8"{ACT}/>', BLUE),
    "move_edge": ('<path d="M13 4H4v16h9"/>' f'<path d="M13 4v16M16 12h6M19.5 9l3 3-3 3"{ACT}/>', BLUE),
    # The solids: a figure's outline, and how far it goes.
    # Two forms that overlap: what is made is in ink, what acts on it in the accent.
    "union": (f'<path d="M3 3.5h12v6h6v11H9v-6H3z"/><path d="M9 14.5v-5h6"{ACT}/><path d="M9 14.5h6v-5"{ACT}/>', BLUE),
    "subtract": (f'<path d="M3 3.5h12v6H9v5H3z"/><path d="M9 9.5h12v11H9z"{ACT}/>', BLUE),
    "intersect": (f'<path d="M9 14.5H3v-11h12v6"/><path d="M15 9.5h6v11H9v-6"/><path d="M9 9.5h6v5H9z"{ACT}/>', BLUE),
    "split": (f'<path d="M3 5h18v14H3z"/><path d="M15.5 2 8.5 22"{ACT}/>', BLUE),
    # A tray, its inner wall in the accent; a block whose top edge is rounded.
    "shell": ('<path d="M3 5v15h18V5"/>' f'<path d="M3 5h4v11h10V5h4"{ACT}/>', BLUE),
    "rim": ('<path d="M3 11v9h18v-9"/>' f'<path d="M3 11a6 6 0 0 1 6-6h6a6 6 0 0 1 6 6"{ACT}/>', BLUE),
    # A block that is no longer there, struck out.
    "delete_solid": ('<path d="M3 8l9-5 9 5v9l-9 5-9-5z" data-dash="4 1.6"/>' f'<path d="M8 8.5l8 8M16 8.5l-8 8"{ACT}/>', BLUE),
    "extrude": ('<path d="M3 13.5l7-4 7 4-7 4z"/>' f'<path d="M3 13.5V20l7 1.5V17.5M17 13.5V20l-7 1.5"/><path d="M10 9.5V2.5M7 5.5l3-3 3 3"{ACT}/>', BLUE),
    # The outline beside its line, and the way it goes round.
    "revolve": ('<path d="M12 3v18" data-dash="4 1.6"/><path d="M12 5h5.5l-2 5 3 9H12"/>' f'<path d="M9.5 8C4.5 8.6 2.5 10.6 2.8 12.6 3 14.4 5.4 15.6 9 16M6.6 13.4 9.4 16l-3 2.4"{ACT}/>', BLUE),
    # A leaning bar with its round end, and the line it runs along.
    "bar": ('<path d="M4.4 15.6 13.6 4.4M10.4 20 19.6 8.8"/><path d="M4.4 15.6c-.9 1.1-.2 2.9 1.4 4.200 1.600 1.300 3.700 1.300 4.600.200"/><path d="M13.6 4.4c.9-1.100 3-1.100 4.600.200 1.600 1.300 2.300 3.100 1.400 4.200-.9 1.100-3 1.100-4.600-.200-1.600-1.300-2.300-3.100-1.400-4.200z"/>' f'<path d="M7.4 17.800 16.600 6.600"{ACT}/>', BLUE),
    # A path with its profile at the foot.
    "sweep": (f'<path d="M3.500 20.500V13A7.500 7.500 0 0 1 11 5.500h9.500"/>' f'<path d="M1.500 17h4v3.500h-4z"{ACT}/>' f'<path d="M17.500 2.500l3 3-3 3"{ACT}/>', BLUE),
    # Steps up to a floor, and the way up.
    "stair": ('<path d="M3 20.500h5v-4.500h5v-4.500h5V7h3.500"/>' f'<path d="M3.500 13 12 5.500M8 5.500h4v4"{ACT}/>', BLUE),
    "offset": ('<path d="M4 3v12a5 5 0 0 0 5 5h12"/>' f'<path d="M10 3v9a2 2 0 0 0 2 2h9"{ACT}/>', BLUE),
    # The modify group's key (V35): a line held by its grips, the grips in the accent.
    "modify": ('<path d="M5.5 18.5 18.5 5.5"/>' f'<path d="M3 16h5v5H3zM9.5 9.5h5v5h-5zM16 3h5v5h-5z"{ACT}/>', BLUE),
    # Design's region and measure tools: a pick inside a closed outline, an area's sign.
    "boundary": ('<path d="M4 5h11l5 6-3 9H6z"/>' f'<circle cx="11" cy="12.5" r="1.5"{ACT} fill="currentColor"/>', OLIVE),
    "area": ('<path d="M4 4h9v7h7v9H4z"/>' f'<path d="M8.5 15h4M10.5 13v4"{ACT}/>', OLIVE),
    # The issue group's key (board "Modes"): a sheet with its title block.
    "place_view": ('<path d="M4 3h16v18H4z"/>' f'<path d="M8 7h8v7H8z"{ACT}/>', INK),
    # A list of parts: a table, the words of its first column in the accent.
    "part_list": ('<path d="M3 4h18v16H3zM3 9h18M10 9v11"/>' f'<path d="M5.5 12.5h2.5M5.5 16.5h2.5"{ACT}/>', INK),
    # A section: the line across a part, its arrows to the side that is looked at.
    "section": ('<path d="M7 8h10v12H7z"/>' f'<path d="M2 14h20M4 14V7M2 9l2-2.5L6 9M20 14V7M18 9l2-2.5L22 9"{ACT}/>', BLUE),
    # An elevation: a front on the line of the ground, seen from below.
    "elevation": ('<path d="M6 17V9l6-5 6 5v8M10 17v-5h4v5"/>' f'<path d="M2 17h20M12 23v-3.5M10 21.5l2-2.5 2 2.5"{ACT}/>', BLUE),
    # A floor plan: walls from above with a door's opening, its leaf and swing in the accent.
    "floor_plan": ('<path d="M10 19H4V4h16v15h-3"/>' f'<path d="M17 19v-7M17 12a7 7 0 0 0-7 7"{ACT}/>', BLUE),
    # A group: two shapes held in one frame; ungroup, the frame open and the shapes apart.
    "group": ('<path d="M7 7h5v5H7z"/><circle cx="15" cy="15" r="2.5"/>' f'<path d="M3 6V3h3M18 3h3v3M21 18v3h-3M6 21H3v-3"{ACT}/>', BLUE),
    # Three sheets of a pile, the one that is laid on top or under in the accent.
    "to_back": (f'<path d="M9 8V3H3v11h5M16 10h5v11H10v-5"{ACT}/>' '<path d="M8 8h8v8H8z"/>', BLUE),
    "to_front": ('<path d="M9 8V3H3v11h5M16 10h5v11H10v-5"/>' f'<path d="M8 8h8v8H8z"{ACT}/>', BLUE),
    "ungroup": ('<path d="M9 10h5v5H9z"/>' f'<path d="M3 6V3h3M6 21H3v-3M15 9l6-6M21 7.5V3h-4.5M15 16l6 5M21 16.5V21h-4.5"{ACT}/>', BLUE),
    # Blocks: a door drawn once; the same with a cross where it goes; the door in pieces.
    "make_block": ('<path d="M4 21V5M4 5a16 16 0 0 1 16 16z"/>' f'<path d="M1.5 21h5M4 18.5v5"{ACT}/>', BLUE),
    "place_block": ('<path d="M3 3h7v7H3zM14 14h7v7h-7z"/>' f'<path d="M17.5 3v8M13.5 7h8"{ACT}/>', BLUE),
    "named_value": ('<path d="M3 4v16M21 4v16"/>' f'<path d="M6 12h12M9 9l-3 3 3 3M15 9l3 3-3 3"{ACT}/>', BLUE),
    "take_apart": ('<path d="M3 9V3h6M15 21h6v-6"/>' f'<path d="M14 10l6-6M20 9V4h-5M10 14l-6 6M4 15v5h5"{ACT}/>', BLUE),
    "restore": ('<path d="M3 9V3h6M15 21h6v-6"/>' f'<path d="M20 4l-6 6M14 5v5h5M4 20l6-6M10 19v-5H5"{ACT}/>', BLUE),
    "issue": ('<path d="M4 3h16v18H4z"/><path d="M4 16h16M13 16v5"/>' f'<path d="M7 12l4-5 3 3 3-3"{ACT}/>', INK),
}

# Section hatches, after the material catalogue (`material::catalogue`): icon units per pattern unit, then the
# families, each (angle, pitch, offset across, dashes) or ("dots", pitch, step, stagger). The scale is the icon's
# own, so every pattern reads at key size; the dotted ones share one, so their densities keep their order.
MATERIALS = {
    "masonry": (1.6, [(45, 2, 0, None)]),
    "stone": (1.5, [(45, 2, 0, None), (135, 6, 0, None)]),
    "concrete": (1.0, [(45, 2.5, 0, (3, 1.5))]),
    "rc": (1.0, [(45, 5, 0, None), (45, 5, 2.5, (3, 1.5))]),
    "precast": (1.0, [(0, 3, 0, None), (90, 3, 0, None)]),
    "lwc": (1.6, [(45, 3, 0, None), ("dots", 1.5, 1.5, 0.75)]),
    "plaster": (2.4, [("dots", 1, 1, 0.5)]),
    "sealant": (2.6, [(45, 1, 0, None), (135, 1, 0, None)]),
    "metal": (1.0, "solid"),
    "timber": (1.75, [(45, 1.2, 0, None)]),
    "panel": (2.2, [(90, 3, 0, None), (90, 3, 1, None)]),
    "glass": (2.0, [(45, 2, 0, (1, 0.5, 1, 3))]),
    "ground": (1.2, [(45, 4, 0, (3, 1)), (135, 4, 0, (3, 1))]),
    "madeground": (2.4, [("dots", 2, 2, 1)]),
    "sand": (2.4, [("dots", 1, 1.3, 0.37)]),
}
LO, HI, MID = 4.0, 20.0, 12.0  # the square the pattern fills


def lines(angle, pitch, across):
    """The family's lines clipped to the square, centred on it: [(start, end)]."""
    a = math.radians(angle)
    d, n = (math.cos(a), -math.sin(a)), (math.sin(a), math.cos(a))
    out, reach = [], (HI - LO) * 0.75
    k = math.floor((-reach - across) / pitch)
    while across + k * pitch <= reach:
        s = across + k * pitch
        p = (MID + n[0] * s, MID + n[1] * s)
        t0, t1 = -1e9, 1e9
        for c, v in ((p[0], d[0]), (p[1], d[1])):
            if abs(v) < 1e-12:
                if not LO < c < HI:
                    t0, t1 = 1, 0
            else:
                lo, hi = sorted(((LO - c) / v, (HI - c) / v))
                t0, t1 = max(t0, lo), min(t1, hi)
        if t1 - t0 > 0.6:
            out.append(((p[0] + d[0] * t0, p[1] + d[1] * t0), (p[0] + d[0] * t1, p[1] + d[1] * t1)))
        k += 1
    return out


def section(scale, families):
    """A material's icon: the square, its families at the hatch's thin pen inside it."""
    if families == "solid":
        return SQUARE.replace("/>", ' fill="solid"/>')
    parts = [SQUARE]
    for f in families:
        if f[0] == "dots":
            _, pitch, step, stagger = (v * scale if i else v for i, v in enumerate(f))
            y, row = MID - math.floor((MID - LO - 1.5) / pitch) * pitch, 0
            while y < HI - 1.4:
                x = LO + 1.5 + (row * stagger) % step
                parts.append(f'<path d="M{x:.2f} {y:.2f}H{HI - 1.2:.2f}" data-dash="0 {step:.2f}" data-w=".65"/>')
                y, row = y + pitch, row + 1
            continue
        angle, pitch, across, dashes = f
        dash = f' data-dash="{" ".join(f"{v * scale:.2f}" for v in dashes)}"' if dashes else ""
        for (x0, y0), (x1, y1) in lines(angle, pitch * scale, across * scale):
            parts.append(f'<path d="M{x0:.2f} {y0:.2f}L{x1:.2f} {y1:.2f}"{dash} data-w=".47"/>')
    return "".join(parts)


DRAWN.update({f"m_{n}": (section(*v), INK) for n, v in MATERIALS.items()})

# Pad tool id -> the Ludwig command it shares an icon with.
SHARED = {
    "pan": "pan",
    "line": "polyline",
    "polyline": "polyline",
    "eraser": "delete",
    "undo": "undo",
    "redo": "redo",
    "home": "zoom fit",
    "open": "import",
    "save": "export",
}

# Ids drawn at both weights (the tool keys); the rest only at the small weight.
TOOLS = ["free", "line", "pan", "select", "match", "pencil", "pen", "ink", "brush", "marker"]
TOOLS += ["eraser", "circle_eraser", "window_eraser", "hatch", "circle_hatch", "window_hatch", "text", "sticky"]
TOOLS += ["dimension", "leader", "level_mark", "polyline", "move", "copy", "rotate", "mirror", "scale", "align", "array"]
TOOLS += ["rule", "square45", "square60", "head", "protractor", "template", "glasses", "cocktail", "compass"]
TOOLS += ["rectangle", "polygon", "construction_line", "grid", "circle", "ellipse", "smooth_curve", "trim", "extend", "break", "join", "equal_parts", "combine", "cut_paper", "scissors", "screen_print", "laser", "neon", "leds", "typewriter", "fillet", "chamfer", "offset", "move_edge", "stretch", "boundary", "area", "paper", "place_view", "part_list", "issue"]
TOOLS += ["modify", "extrude", "revolve", "bar", "stair", "sweep", "union", "subtract", "intersect", "split", "shell", "rim", "delete_solid", "make_block", "place_block", "named_value", "take_apart", "restore", "section", "elevation", "floor_plan", "group", "ungroup", "to_front", "to_back"]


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
