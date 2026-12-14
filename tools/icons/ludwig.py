"""Ludwig command icons (draft 4): the source drawings that other clients share. Arrowheads are filled triangles.

A tool that does what a Ludwig command does shows that command's icon: same drawing, same colour, same seed.
Each entry is name -> (drawing, colour, acting part indices, filled part indices)."""

INK, BLUE, OCHRE, CLAY, OLIVE = "#1C1B19", "#2B4C8C", "#8F661A", "#A84A2C", "#5E6A3C"

ZOOM_CORNERS = '<path d="M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5"/>'

# Colour says what kind of action a command is: look and measure, draw, make and cut, change and accept, file.
COMMANDS = {
    "pan": (
        '<path d="M12 6.4v11.2M6.4 12h11.2"/>'
        '<path d="M8.8 6.4 12 2.4l3.2 4zM8.8 17.6l3.2 4 3.2-4zM6.4 8.8 2.4 12l4 3.2zM17.6 8.8l4 3.2-4 3.2z"/>',
        BLUE, [], [1],
    ),
    "zoom fit": (
        ZOOM_CORNERS + '<path d="M8 17v-6l4-3.5 4 3.5v6z"/>',
        BLUE, [1], [],
    ),
    "line": (
        '<path d="M4 20 20 4"/><circle cx="4" cy="20" r="2"/><circle cx="20" cy="4" r="2"/>',
        OCHRE, [1, 2], [1, 2],
    ),
    "polyline": (
        '<path d="M3 19l5-9 6 5 7-11"/><circle cx="8" cy="10" r="1.8"/><circle cx="14" cy="15" r="1.8"/>',
        OCHRE, [1, 2], [1, 2],
    ),
    "delete": (
        '<path d="M3.5 14.5l8.5-8.5 7.5 7.5-6 6H8.5z"/><path d="M8 10.5l7.5 7.5"/><path d="M15 21h6"/>',
        OLIVE, [], [0],
    ),
    "undo": ('<path d="M9 12h6a5 5 0 0 1 0 10h-3"/><path d="M9.4 8.6 3.4 12l6 3.4z"/>', INK, [], [1]),
    "redo": ('<path d="M15 12H9a5 5 0 0 0 0 10h3"/><path d="m14.6 8.6 6 3.4-6 3.4z"/>', INK, [], [1]),
    "import": ('<path d="M12 3v8.6M4 17v4h16v-4"/><path d="M8.8 11.6l3.2 4 3.2-4z"/>', INK, [], [1]),
    "export": ('<path d="M12 15V6.4M4 17v4h16v-4"/><path d="M8.8 6.4 12 2.4l3.2 4z"/>', INK, [], [1]),
}
