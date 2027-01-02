"""What the Ludwig Pad's icons are drawn from: each its shapes on the 24-unit grid and the colour of the part that marks
(pad.py draws them with the pen). Instruments lie tip down-left."""
import math

from ludwig import BLUE, CLAY, INK, OCHRE, OLIVE

GRAPHITE, MUTED = "#4F5358", "#66696F"
ACT = ' stroke="#A84A2C"'
# A magnifier: a round lens as large as the key lets it be, and only the end of its stick.
LENS = '<circle cx="11" cy="11" r="9.8"/><path d="M18.2 18.2l2.6 2.6"/>'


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
    # A stick of chalk, worn at its end, and the dust of its line.
    "chalk": (
        f'<path d="{poly(at(2.5, -2.2), at(3.6, 0.4), at(2.9, 2.6), at(20, 2.6), at(20, -2.6), at(3.4, -2.6))}"/>'
        f'<path d="{poly(at(7, -2.6), at(7, 2.6), close=False)}"/>'
        f'<path d="M2 21.6H5.4M7.4 21.9H9.6M11.8 21.5H15.6M17.6 21.8H18.8"{ACT}/>',
        CLAY,
    ),
    # A stick of pastel in its paper sleeve, and the broad field it leaves.
    "pastel": (
        f'<path d="{band(3, 9, 2.6)}"/>'
        f'<path d="{band(9, 20, 3.4)}"/>'
        f'<path d="M1.8 21.9H13.6M2.6 20.4H4.2"{ACT}/>',
        OCHRE,
    ),
    # A twig of charcoal: thin, a little crooked, and its one soft line.
    "charcoal": (
        f'<path d="{poly(at(2.2, -0.6), at(3, 1.2), at(11, 1.9), at(21, 1.2), at(21, -1.4), at(12, -0.9), at(3.2, -1.6))}"/>'
        f'<path d="M2 21.8C6 20.6 10 22.6 15.6 21.4"{ACT}/>',
        INK,
    ),
    # A round brush full of water, and the pool it leaves, darker at its rim.
    "ink_wash": (
        f'<path d="{poly(at(1.5, 0), at(4, -2.4), at(8, -2.9), at(10.5, -1.5), at(10.5, 1.5), at(8, 2.9), at(4, 2.4))}"/>'
        f'<path d="{band(10.5, 22, 1.5, 0.8)}"/>'
        '<path d="M1.6 20.4C4 18.6 7 20.8 10 19.8C13 18.8 15.6 19.4 15.4 21.2C15.2 23 11 22.6 7.6 22.2C4.2 21.8 0.6 22.4 1.6 20.4Z" fill="wash"/>'
        f'<path d="M1.6 20.4C4 18.6 7 20.8 10 19.8C13 18.8 15.6 19.4 15.4 21.2C15.2 23 11 22.6 7.6 22.2C4.2 21.8 0.6 22.4 1.6 20.4Z"{ACT}/>',
        INK,
    ),
    # A cup of coffee, and the ring that it leaves.
    "coffee": (
        '<path d="M4.4 4.4H16.6V9.6C16.6 13.6 14 15 10.5 15C7 15 4.4 13.6 4.4 9.6Z"/>'
        '<path d="M16.6 6.2C20.8 5.2 21.2 11.4 16.2 11.4M4.4 7.2H16.6"/>'
        f'<path d="M3.6 19.6C5.6 17.6 15.4 17.6 17.4 19.6 15.4 22.2 5.6 22.2 3.6 19.6Z"{ACT}/>',
        OCHRE,
    ),
    # A can with its nozzle, and the cloud it blows to the left.
    "spray": (
        '<path d="M10.6 21V11.4C10.6 9.6 12 8.6 13.4 8.6H17.8C19.2 8.6 20.6 9.6 20.6 11.4V21Z"/>'
        '<path d="M10.6 13H20.6V17.4H10.6Z" fill="wash"/>'
        '<path d="M13.8 8.6V5.6H17.4V8.6"/>'
        f'<path d="M10.8 6.4H10.4M8 4.2H7.6M8 8.6H7.6M5 2.8H4.6M4.8 6.4H4.4M5 10H4.6M2 4.6H1.6M2 8.2H1.6"{ACT}/>',
        OCHRE,
    ),
    # A palette with its thumb hole, three paints on it, and the brush that lies across.
    "watercolour": (
        '<path d="M2 13.4C1.6 8.4 6 5 11 5.2C16.4 5.4 20 8.8 19.8 13C19.6 16 16.8 15.4 15 15.8C12.8 16.4 14.6 19.2 11.6 19.8C6.8 20.6 2.4 18 2 13.4Z"/>'
        '<path d="M5 12.6C5 11 7.6 11 7.6 12.6C7.6 14.2 5 14.2 5 12.6Z" fill="wash"/>'
        '<path d="M8 8.8C8 7.4 10.4 7.4 10.4 8.8C10.4 10.2 8 10.2 8 8.8Z" fill="wash"/>'
        f'<path d="M13.4 9.8C13.4 8.2 16 8.2 16 9.8C16 11.4 13.4 11.4 13.4 9.8Z"{ACT}/>'
        '<path d="M12.4 15 22 3.4"/>',
        OCHRE,
    ),
    # A flat brush, and the thick stroke it lays, in furrows.
    "oil": (
        '<path d="M2 15.6H13.6L15.4 17 13.8 18 15.6 19.4 13.6 20.6H2Z" fill="wash"/>'
        '<path d="M2 15.6H13.6L15.4 17 13.8 18 15.6 19.4 13.6 20.6H2Z"/>'
        f'<path d="M4 17.4H11M5.4 19H12"{ACT}/>'
        '<path d="M10.6 13 15 8.6 18.4 12 14 15.6M15 8.6 16.8 6.8 20.2 10.2 18.4 12M18.6 8.4 22.4 2.6"/>',
        OCHRE,
    ),
    # A tube of paint, and what came out of it.
    "acrylic": (
        '<path d="M9 9.4 12.6 5.8 21.6 11.6 15.4 18Z" fill="wash"/>'
        '<path d="M9 9.4 12.6 5.8 21.6 11.6 15.4 18ZM20.2 9.6 23 12.6 17 19 14.2 16.2M8.2 8 11 5.2 12.6 5.8M9 9.4 8.2 8M8.8 7.4 7 5.6 8.8 3.8 10.6 5.6"/>'
        f'<path d="M6.6 7.6C4 9 6.8 11.4 4.4 13C2 14.8 6 16.6 3.4 19"{ACT}/>',
        OCHRE,
    ),
    # A round tuft that comes to a point, and the swelling line it leaves.
    "hair": (
        '<path d="M5.4 14.4C6 11.4 7.8 9.4 10 8.8L12.4 11.2C11.8 13.4 9.2 14.8 5.4 14.4Z" fill="wash"/>'
        '<path d="M5.4 14.4C6 11.4 7.8 9.4 10 8.8L12.4 11.2C11.8 13.4 9.2 14.8 5.4 14.4ZM10 8.8 12 6.8 14.4 9.2 12.4 11.2M13.2 8 20.6 1.6"/>'
        f'<path d="M3 19.4C7 16.8 10 22 14 19.4C16 18 18.4 18.2 21 19.4"{ACT}/>',
        INK,
    ),
    # A flat row of bristles, and the streaks of a brush that is nearly dry.
    "bristle": (
        '<path d="M8 9.6H16V14.6H8Z" fill="wash"/>'
        '<path d="M8 9.6V14.6M10 9.6V15M12 9.6V14.6M14 9.6V15M16 9.6V14.6M7.4 6.4H16.6V9.6H7.4ZM10.6 6.4 11.2 1.6H12.8L13.4 6.4"/>'
        f'<path d="M4 17.4H18M6 19.2H21M4 21H13"{ACT}/>',
        INK,
    ),
    # A cranked blade with its handle, and the flat of paint it spreads.
    "knife": (
        '<path d="M2 17.4 12.6 16.2 13.6 19.6 3 20.8Z" fill="wash"/>'
        '<path d="M12.6 16.2 13.6 19.6 3 20.8 2 17.4"/>'
        '<path d="M3.6 15.4C5.4 11.6 9.4 9.8 12.4 11.4C13.6 12 13.8 13.4 12.8 14.2ZM12.6 11.6 15 9.2M14 8.2 16 10.2 22.2 4 20.2 2Z"/>'
        f'<path d="M4.6 19H10.6"{ACT}/>',
        OCHRE,
    ),
    # A strip of paper tape, torn at both ends, and the lines it kept off.
    "tape": (
        '<path d="M2 15.2 4 13.4 3.2 11.6 5.4 10 4.8 8.2 21.4 3.6 20.4 5.8 22 7.2 20.6 9 21.6 10.6 4.4 17.2Z" fill="wash"/>'
        '<path d="M2 15.2 4 13.4 3.2 11.6 5.4 10 4.8 8.2 21.4 3.6 20.4 5.8 22 7.2 20.6 9 21.6 10.6 4.4 17.2Z"/>'
        f'<path d="M8 2V5.4M8 18V22M12.5 1.6V4.2M12.5 16V22M17 14.4V22"{ACT}/>',
        OCHRE,
    ),
    # A card with a shape cut out of it, and paint where it is open.
    "stencil": (
        '<path d="M3 5H21V20H3Z" fill="wash"/>'
        '<path d="M3 5H21V20H3Z"/>'
        '<path d="M12 8 16.4 12.5 12 17 7.6 12.5Z"/>'
        f'<path d="M10 12.5H10.4M12 10.6H12.4M12 14.4H12.4M13.8 12.5H14.2M12 12.5H12.4"{ACT}/>',
        OCHRE,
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
    # The properties window: a tag.
    "properties": ('<path d="M3.2 3.9L11.9 3.1L21.3 12.6L12.9 21.2L3.6 12.1Z"/>' f'<circle cx="8" cy="8" r="1.75"{ACT} fill="currentColor"/>', INK),
    # Choose by: a stair, each step what is left of the one before.
    "choose": ('<path d="M2.9 4.1L20.9 3.9M4.6 5.2L4.7 11.1L20.8 10.9M9.5 12.2L9.6 18.1"/>' f'<path d="M9.6 18.1L20.9 17.9"{ACT}/>', INK),
    # What helps the hand to be exact: a right angle with a ray at a step between, and the point it snaps to.
    "materials": ('<circle cx="12" cy="12" r="9.4"/><path d="M12.2 2.7C6.9 6.9 6.9 17.2 12 21.3"/>' f'<path d="M14.6 7.9L18.7 5.9M13.7 12.2L21.2 8.6M14 16.1L21 12.9M15.4 19.6L20 17.2"{ACT}/>', INK),
    # Pictures one behind the other, the first of a house.
    "scenes": ('<path d="M6.8 6.6V3.2L21.4 3.4L21.2 14.6L18.1 14.4M2.8 6.8L18 6.6L17.9 19.9L3 20.1Z"/>' f'<path d="M6.4 16.8L6.5 12.6L10.4 9.7L14.4 12.5L14.3 16.8"{ACT}/>', INK),
    "assist": ('<path d="M4.1 2.9L4.3 20.2L21.2 19.9M4.6 19.8L15.2 9.3"/>' f'<path d="M15.1 4.1L20.3 4L20.4 9.2L15.2 9.3Z"{ACT}/>', INK),
    "work_plane": ('<path d="M2 14L10 8L22 11L14 18Z" fill="wash"/>' f'<path d="M12 13V2M9 5L12 2L15 5"{ACT}/>', BLUE),
    # A drawing that goes up from where it lay.
    "move_drawing": ('<path d="M2 18.5L10 13.5L22 16L14 21Z"/><path d="M2 8L10 3L22 5.5L14 10.5Z" fill="wash"/>' f'<path d="M12 17V12M9.6 14.2L12 11.8L14.4 14.2"{ACT}/>', BLUE),
    # The rail's own key: the book on file.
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
    # A new folder of a list (V545).
    "folder": ('<path d="M3 19.5V5H9.5L12 8H21V19.5Z"/>' f'<path d="M12 10.8v6M9 13.8h6"{ACT}/>', INK),
    # A window that stays open (V277).
    "pin": ('<path d="M8.5 3.5h7M10 3.5V10l-3.2 4h10.4L14 10V3.5M12 14v7"/>', INK),
    # The value keys' swap: fill and outline trade colours (H10).
    "swap": (
        '<path d="M7 17V11C7 8.8 8.8 7 11 7H16.4"/>'
        '<path d="M16 4.2 20.2 7 16 9.8z" fill="currentColor"/><path d="M4.2 16.6 7 20.8 9.8 16.6z" fill="currentColor"/>',
        INK,
    ),
    "arc": (
        '<path d="M4.5 17C5.5 7 15 3.5 20 9"/>'
        f'<circle cx="4.5" cy="17" r="1.25"{ACT} fill="currentColor"/><circle cx="20" cy="9" r="1.25"{ACT} fill="currentColor"/>',
        BLUE,
    ),
    # The zoom keys: one round lens on a short stick, and in it what each brings into view (V321).
    "zoom_in": (LENS + f'<path d="M6 11h10M11 6v10"{ACT}/>', BLUE),
    "zoom_out": (LENS + f'<path d="M6 11h10"{ACT}/>', BLUE),
    "zoom_all": (LENS + f'<path d="M11 5l5.2 3v6L11 17 5.8 14V8zM5.8 8l5.2 3 5.2-3M11 11v6"{ACT}/>', BLUE),
    "zoom_selection": (LENS + f'<path d="M7.6 5.4L16.6 11.4L12.4 12.4L10.4 16.4Z"{ACT} fill="currentColor"/>', BLUE),
    "zoom_window": (LENS + f'<path d="M5.4 7.6H16.6V14.4H5.4Z"{ACT}/>', BLUE),
    "zoom_home": (LENS + f'<path d="M6.8 15.8V9.8L11 5.8L15.2 9.8V15.8Z"{ACT}/>', BLUE),
    "zoom_previous": (LENS + f'<path d="M16.2 15.4C16.8 11 13.4 9 9 9.2"{ACT}/>' f'<path d="M10 5.4L5 9.3L10.2 13Z"{ACT} fill="currentColor"/>', BLUE),
    "zoom_next": (LENS + f'<path d="M5.8 15.4C5.2 11 8.6 9 13 9.2"{ACT}/>' f'<path d="M12 5.4L17 9.3L11.8 13Z"{ACT} fill="currentColor"/>', BLUE),
    "calibrate": (LENS + f'<path d="M5.6 6.8H16.4V13H5.6ZM8.2 15.8H13.8"{ACT}/>', BLUE),
    # The layer rows' keys.
    "eye": ('<path d="M2.6 12.2C6 6.9 9 5.6 12.1 5.6C15.4 5.6 18.4 7.2 21.4 12.1C18.2 16.9 15.2 18.4 12 18.4C8.8 18.4 5.6 16.8 2.6 12.2Z"/><circle cx="12" cy="12.1" r="3.1" fill="currentColor"/>', INK),
    "eye_faded": ('<path d="M2.6 12.2C6 6.9 9 5.6 12.1 5.6C15.4 5.6 18.4 7.2 21.4 12.1C18.2 16.9 15.2 18.4 12 18.4C8.8 18.4 5.6 16.8 2.6 12.2Z" stroke-dasharray="2.6 3.4"/><circle cx="12" cy="12.1" r="3.1"/>', INK),
    "eye_shut": ('<path d="M2.8 9.6C6 13.6 9 14.9 12 14.9C15.2 14.9 18.2 13.4 21.2 9.5"/><path d="M5.6 13.3L3.6 16.2M12 15.2V18.8M18.4 13.2L20.5 16"/>', INK),
    "plus": ('<path d="M12 4.6L12.1 19.4M4.6 12.1L19.4 11.9"/>', INK),
    "send": ('<path d="M12 20.4L12.2 4.6M5.4 11L12.2 4.3L18.8 11.1"/>', INK),
    "list": ('<path d="M3.6 6.1L20.4 5.9M3.7 12.1L20.3 12M3.6 18L14.2 18.1"/>', INK),
    "search": ('<path d="M10.4 4a6.3 6.3 0 1 0 .02 0M15.2 15L20.4 20.3"/>', INK),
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
    # A spiral, where it begins and where it ends in the accent.
    "spiral": (
        '<path d="M11.2 12a1.6 1.6 0 0 1 3.2 0a3.6 3.6 0 0 1-7.2 0a5.6 5.6 0 0 1 11.2 0a7.6 7.6 0 0 1-15.2 0"/>'
        f'<circle cx="11.2" cy="12" r="1.25"{ACT} fill="currentColor"/><circle cx="3.2" cy="12" r="1.25"{ACT} fill="currentColor"/>',
        OCHRE,
    ),
    "grid": ('<path d="M7.1 8.7L6.9 21.3M16.2 8.6L16.4 21.2M3 13.1L21.2 12.9M3.1 18.2L21 18.4"/>' f'<circle cx="7" cy="5.7" r="2.8"{ACT}/><circle cx="16.2" cy="5.6" r="2.8"{ACT}/>', INK),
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
    # The simple shapes: each its outline, and what makes it that one in the accent.
    "box": ('<path d="M3 7.5l9-5 9 5v9l-9 5-9-5z"/>' f'<path d="M3 7.5l9 5 9-5M12 12.5v9"{ACT}/>', BLUE),
    "cylinder": ('<path d="M5 5.5v13C5 20.2 8.1 21.5 12 21.5C15.9 21.5 19 20.2 19 18.5V5.5"/>' f'<path d="M5 5.5C5 3.84 8.13 2.5 12 2.5C15.87 2.5 19 3.84 19 5.5C19 7.16 15.87 8.5 12 8.5C8.13 8.5 5 7.16 5 5.5z"{ACT}/>', BLUE),
    "cone": ('<path d="M4.5 18.5L12 2.5L19.500 18.500"/>' f'<path d="M4.5 18.5C4.5 16.84 7.86 15.5 12 15.5C16.14 15.5 19.5 16.84 19.5 18.5C19.5 20.16 16.14 21.5 12 21.5C7.86 21.5 4.5 20.16 4.5 18.5z"{ACT}/>', BLUE),
    "sphere": ('<circle cx="12" cy="12" r="9.5"/>' f'<path d="M2.5 12C2.5 10.23 6.75 8.8 12 8.8C17.25 8.8 21.5 10.23 21.5 12C21.5 13.77 17.25 15.2 12 15.2C6.75 15.2 2.5 13.77 2.5 12z"{ACT}/>', BLUE),
    "ring": ('<path d="M2 12C2 8.13 6.48 5 12 5C17.52 5 22 8.13 22 12C22 15.87 17.52 19 12 19C6.48 19 2 15.87 2 12z"/>' f'<path d="M7.4 11C7.4 9.73 9.46 8.7 12 8.7C14.54 8.7 16.6 9.73 16.6 11C16.6 12.27 14.54 13.3 12 13.3C9.46 13.3 7.4 12.27 7.4 11z"{ACT}/>', BLUE),
    "helix": ('<path d="M5 19C7 21.500 17 20 19 16.500M5 13.500C7 16 17 14.500 19 11M5 8C7 10.500 17 9 19 5.500"/>' f'<path d="M19 16.500C18 14 6 11.500 5 13.500M19 11C18 8.500 6 6 5 8"{ACT}/>', BLUE),
    # A path with its profile at the foot.
    "loft": ('<path d="M2.500 17l9.500-4 9.500 4L12 21z"/><path d="M2.500 17L8.500 6.500M21.500 17L15.500 6.500M12 21V9"/>' f'<path d="M8.500 6.500L12 5l3.500 1.500L12 9z"{ACT}/>', BLUE),
    # A roof over its plan: one end hipped, the other a gable in the accent.
    "roof": ('<path d="M2 17.500L8.500 14H22.500L16 17.500z"/><path d="M8.500 14L10 6.500L19 6.500L22.500 14M19 6.500L16 17.500"/>' f'<path d="M2 17.500L10 6.500"{ACT}/>', BLUE),
    # Ground cut open: its surface, the level bottom, and a height at a place in the accent.
    "site": ('<path d="M2 15.500L8.500 12L14 14L22 7.500V20.500H2z"/>' f'<path d="M8.500 12V4M5.500 4h6"{ACT}/>', BLUE),
    "panel": ('<path d="M3 20.500L7.500 6 21 3.500 17 18z"/>' f'<path d="M3 20.500L17 18"{ACT}/><path d="M9.500 14.500l3.500-6M13 14l2.500-4.500"/>', BLUE),
    "sweep": (f'<path d="M3.500 20.500V13A7.500 7.500 0 0 1 11 5.500h9.500"/>' f'<path d="M1.500 17h4v3.500h-4z"{ACT}/>' f'<path d="M17.500 2.500l3 3-3 3"{ACT}/>', BLUE),
    # A wall seen from above its end, with its thickness in the accent.
    "types": ('<path d="M3 9L17 3L21 5V16L7 22L3 20Z M3 9L7 11L21 5M7 11V22"/>' f'<path d="M3 9L7 11V22L3 20Z"{ACT}/>', BLUE),
    # Steps up to a floor, and the way up.
    "stair": ('<path d="M3 20.500h5v-4.500h5v-4.500h5V7h3.500"/>' f'<path d="M3.500 13 12 5.500M8 5.500h4v4"{ACT}/>', BLUE),
    "offset": ('<path d="M4 3v12a5 5 0 0 0 5 5h12"/>' f'<path d="M10 3v9a2 2 0 0 0 2 2h9"{ACT}/>', BLUE),
    # The modify group's key (V35): a line held by its grips, the grips in the accent.
    "modify": ('<path d="M5.5 18.5 18.5 5.5"/>' f'<path d="M3 16h5v5H3zM9.5 9.5h5v5h-5zM16 3h5v5h-5z"{ACT}/>', BLUE),
    # Design's region and measure tools: a pick inside a closed outline, an area's sign.
    "boundary": ('<path d="M4 5h11l5 6-3 9H6z"/>' f'<circle cx="11" cy="12.5" r="1.5"{ACT} fill="currentColor"/>', OLIVE),
    "area": ('<path d="M4 4h9v7h7v9H4z"/>' f'<path d="M8.5 15h4M10.5 13v4"{ACT}/>', OLIVE),
    # A tape measure with its tape run out.
    "measure": ('<path d="M3 17.5V9.5a5.5 5.5 0 0 1 11 0V17.5Z"/>' f'<path d="M14 17.5H22M17 17.5V14.5M20 17.5V14.5"{ACT}/><circle cx="8.5" cy="10" r="2"/>', OLIVE),
    # The issue group's key (board "Modes"): a sheet with its title block.
    "place_view": ('<path d="M4 3h16v18H4z"/>' f'<path d="M8 7h8v7H8z"{ACT}/>', INK),
    # Edit paper: a sheet whose corner is pulled out.
    "edit_paper": ('<path d="M4 3h11v14H4z"/>' f'<path d="M15 17l5.5 4.5M20.5 17.5v4h-4"{ACT}/>', INK),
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
    # A recipe: a bay of the same steps, built once more where the cross is; kept, the bay in a folder's frame.
    "recipe": ('<path d="M3 20V9h7v11M3 13h7"/>' f'<path d="M14 20V9h7v11M14 13h7M17.5 2v5M15 4.5h5"{ACT}/>', BLUE),
    "keep_recipe": ('<path d="M7 18v-7h10v7M7 14h10"/>' f'<path d="M3 7V3h4M17 3h4v4M21 17v4h-4M7 21H3v-4"{ACT}/>', BLUE),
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
    "open": "import",
    "save": "export",
}

# Ids drawn at both weights (the tool keys); the rest only at the small weight.
TOOLS = ["free", "line", "pan", "select", "match", "pencil", "pen", "ink", "brush", "marker", "chalk", "pastel", "charcoal", "ink_wash", "coffee", "watercolour", "spray", "oil", "acrylic", "knife", "hair", "bristle", "tape", "stencil"]
TOOLS += ["eraser", "circle_eraser", "window_eraser", "hatch", "circle_hatch", "window_hatch", "text", "sticky"]
TOOLS += ["dimension", "leader", "level_mark", "polyline", "move", "copy", "rotate", "mirror", "scale", "align", "array"]
TOOLS += ["rule", "square45", "square60", "head", "protractor", "template", "glasses", "cocktail", "compass"]
TOOLS += ["rectangle", "polygon", "construction_line", "grid", "circle", "ellipse", "spiral", "smooth_curve", "trim", "extend", "break", "join", "equal_parts", "combine", "cut_paper", "scissors", "screen_print", "laser", "neon", "leds", "typewriter", "fillet", "chamfer", "offset", "move_edge", "stretch", "boundary", "area", "measure", "paper", "edit_paper", "place_view", "part_list", "issue"]
TOOLS += ["modify", "extrude", "revolve", "bar", "box", "cylinder", "cone", "sphere", "ring", "helix", "types", "stair", "loft", "roof", "site", "panel", "sweep", "union", "subtract", "intersect", "split", "shell", "rim", "delete_solid", "make_block", "place_block", "named_value", "take_apart", "restore", "section", "elevation", "floor_plan", "group", "ungroup", "to_front", "to_back"]
