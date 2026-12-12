"""Ludwig command icons (draft 3): the source drawings that other clients share.

A tool that does what a Ludwig command does shows that command's icon: same drawing, same colour, same seed.
Each entry is name -> (drawing, colour, acting part indices, filled part indices)."""

INK, BLUE, OCHRE, CLAY, OLIVE = "#1C1B19", "#2B4C8C", "#8F661A", "#A84A2C", "#5E6A3C"

# Colour says what kind of action a command is: look and measure, draw, make and cut, change and accept, file.
COMMANDS = {
    "pan": ('<path d="M12 3v18M3 12h18M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3"/>', BLUE, [], []),
    "zoom fit": (
        '<path d="M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5"/><path d="M8 17v-6l4-3.5 4 3.5v6z"/>',
        BLUE, [1], [],
    ),
    "line": (
        '<path d="M4 20 20 4"/><circle cx="4" cy="20" r="1.6"/><circle cx="20" cy="4" r="1.6"/>',
        OCHRE, [1, 2], [1, 2],
    ),
    "polyline": ('<path d="M3 19l5-9 6 5 7-11"/>', OCHRE, [], []),
    "delete": (
        '<path d="M3.5 14.5l8.5-8.5 7.5 7.5-6 6H8.5z"/><path d="M8 10.5l7.5 7.5"/><path d="M15 21h6"/>',
        OLIVE, [], [0],
    ),
    "undo": ('<path d="M9 7 4 12l5 5M4 12h11a5 5 0 0 1 0 10h-3"/>', INK, [], []),
    "redo": ('<path d="m15 7 5 5-5 5M20 12H9a5 5 0 0 0 0 10h3"/>', INK, [], []),
    "import": ('<path d="M12 3v12M8 11l4 4 4-4M4 17v4h16v-4"/>', INK, [], []),
    "export": ('<path d="M12 15V3M8 7l4-4 4 4M4 17v4h16v-4"/>', INK, [], []),
}
