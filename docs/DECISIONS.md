# Decisions

One entry per irreversible choice: what was decided, the evidence, what was
rejected, and what would reverse it. Reproducible detail and acceptance
criteria live here; machine-specific measurements stay in the ignored
`lab/research/` directory.

The entries live in `docs/decisions/`, one file per area; read the index, then only the file you need.
A reference elsewhere of the form DECISIONS "Title" names an entry listed here. In each file the
standing entries come first, then dated ones, newest first. An entry is accepted unless its heading says
Open or Proposed. A new entry goes at the top of its area's dated entries, with its line here.

## Kernel, base maths and materials: [decisions/kernel.md](decisions/kernel.md)

- A cone cut at a slant has edges that are ellipses (6.4, 2026-12-31)
- A ball's face has any outline of circles (6.4, 2026-12-31)
- Two equal cylinders cross in two ellipses (6.5, 2026-12-31)
- A reflection belongs to a place of a part (V358, 2026-12-29)
- A corner between two great circles stays (X20, 2026-12-24)
- Parts a hair apart touch, where a join else has no answer (X19, 2026-12-24)
- G7, one way to write a curve between 2D and 3D: its receipt (V155, 2026-12-24)
- Accepted: kernel provenance
- Accepted direction: modeling kernel
- The 2D kernel is a crate on K0 (D1, 2026-12-13)
- K0 is the base maths; sketch and material values are typed (2026-12-12)
- Materials crate, M1: section hatches as line families (2026-12-12)
- Kernel numeric model (2026-12-11)
- Curves that are neither straight nor round are one arm with a short list inside (F3, 2026-12-23)
- The solids leave as one STEP file (K5c, 2026-12-23)
- A STEP file is read whole or refused by its line (6.7, 2026-12-31)
- Edges are rounded on the body itself (K5b, 2026-12-23)
- A shell and eased rims are values of the part (K5a, K5b, 2026-12-23)
- A corner is stored, a face keeps its plane (K1, 2026-12-21)
- A cut is taken just above its plane (K2a, 2026-12-22)
- Arcs stand for a smooth curve in a solid (B6, 2026-12-30)
- A solid's edge may be a part of an ellipse (F3b, 2026-12-23)
- An open cut of a cone is kept as cubics (F3b, 2026-12-23)
- Cones, balls and rings are one surface (K3b, 2026-12-23)
- A part says how it is made: its depth or its turn (K3b, 2026-12-23)
- Where two bodies touch is decided once (S2, 2026-12-23)
- An edge may be an arc, and no face goes right round (S1, 2026-12-22)
- Topology references are generative names (2026-12-09)

## What a project holds: [decisions/project.md](decisions/project.md)

- One modelling space, and the sheets apart (2026-12-22)
- 2D and 3D each have the whole window (2026-12-23)
- Layers hold kind, look and visibility (2026-12-22)
- The project is a book, and a page shows a figure through a placed view (V93, 2026-12-22)
- One transaction for a linked project (V53, V65, 2026-12-19)
- A book is read whole or not at all (O11, 2026-12-24)
- Ludwig's own file is `.mies` (O11, V147, 2026-12-24)
- The inside of a `.mies` file is a zip of stored parts (O11, 2026-12-24)

## Blocks, parts and edges: [decisions/items.md](decisions/items.md)

- A block is a figure, and a copy is a view of it (R3, 2026-12-22)
- A family is a block with named values, and its rules move its own edges (R5, 2026-12-22)
- A group is a name its items share (R4, 2026-12-22)
- A part may be made with others (K2c, V135, 2026-12-23)
- A part is split by a line of its figure (K2f, V135, 2026-12-23)
- A picked part says what it stands beside (K5a, V136, 2026-12-23)
- A construction line is an item without end (F1, 2026-12-23)
- What is kept on an edge follows the stretch of it (F2, 2026-12-23)
- Closed shapes are combined by one rule on one arrangement (F2, 2026-12-23)
- An inward offset can follow neighbouring sides (2026-12-29)

## What is known of a part: [decisions/data.md](decisions/data.md)

- A material is a record of the project, and shows in Paper at once (V291, V375, 2026-12-30)
- A part keeps the id of its building type and its own sizes (V358, 2026-12-29)
- A line type made by hand is lines on top of one another (2.5, V281, V282, 2026-12-31)
- The project keeps line types by name, and a line keeps its pieces (2.18, V403, 2026-12-31)
- An exact pen is as wide as its paper says (G3, V155, 2026-12-24)
- G2, data with one core: its receipt (V156, 2026-12-24)
- A cut is hatched by the material of its part (V162, G2, 2026-12-24)
- What is of glass is seen through (FH4, 2026-12-24)
- One question finds parts (G2, V156, 2026-12-24)
- A part's record is small, and a place says only what differs (G2, V156, 2026-12-24)
- A project names its levels (G2, X14, 2026-12-24)
- A part says what it is, and has properties by name (K2e, V135, 2026-12-23)
- A stair's opening is a solid of its own (6.12, V402, 2026-12-31)
- A place of a part keeps its number (G2, V156, 2026-12-24)
- A page lists the parts, and keeps none of the rows (K2g, 2026-12-23)

## Views of the building: [decisions/views.md](decisions/views.md)

- Every project has ten views (2.14, V395, 2026-12-30)
- A drawing goes to another plane by a command of its own (V169, OC10, 2026-12-29)
- A work plane opens a new figure (V348, 2026-12-29)
- A drawing shows the model, and a solid's outline is the model's own (V271, ON1, 2026-12-27)
- A simple shape is a usual solid, and its sizes are read from its lines (1.4, V320, V336, 2026-12-29)
- A loft and a climb are records of their own, a panel is not (1.5, V367, 2026-12-29)
- A roof is a record of its own: one slope, and the sides that differ (6.2, V373, 2026-12-31)
- A way in space is kept as it is said, from the solid's own place (6.3, V320, 2026-12-29)
- Views lay themselves out on a page (V161, G1, 2026-12-24)
- A placed view says its name and its scale (V160, G1, 2026-12-24)
- A page starts at 0, 0 and lies on no other (V155, G1, 2026-12-24)
- A view is one record (V155, G1, 2026-12-24)
- Every view follows a change at once (V152, VC1, 2026-12-24)
- A floor plan is cut from the solids (X12, V145, 2026-12-24)
- An elevation is seen from a line of the plan (K4, V137, 2026-12-23)
- A section is a figure the engine fills (S1b, 2026-12-22)
- A mode is keys alone, and the view in hand is a thing of its own (V411 to V413, 2026-12-31)

## A view of 3D: [decisions/camera.md](decisions/camera.md)

- A section opens in 3D by its own plane (4.7, V400, 2026-12-31)
- A kept view is a camera (4.3, CAM2, 2026-12-30)
- A scene is a kept view, and their order is the show (4.4, CAM3, 2026-12-30)
- A walk is a kept view that goes along (4.5, CAM4, 2026-12-30)
- A 3D view has a look of its own (V153, V164, VC2, 2026-12-24)
- A view on its way is worked out in the engine (CAM1, 2026-12-27)
- A picture of a view is painted aside, by the painter of the window (CAM5 a, 2026-12-27)

## Interaction [decisions/interaction.md](decisions/interaction.md)

- A solid is scaled and stretched by the lines it is made from (T11, V252, 2026-12-30)
- Keep the two drawing choices and the hand settings independent (V297, V347, 2026-12-29)

## Both programs and the test site: [decisions/application.md](decisions/application.md)

- Open: implementation choices within the approved architecture
- The open engine runs locally and headlessly (V55–V63, 2026-12-19)
- Typed commands: a line of their own, in two states with the shortcuts (V150, T1, 2026-12-24)
- A tool says itself what it wants and what can be set of it (V150, T2, 2026-12-24)
- A typed place is a tap exactly there (V150, T3, 2026-12-24)
- A key belongs to its command and works where the command does (V150, T4, 2026-12-24)
- Sketch, 2D and 3D are modes of one program (V267–V276, 2026-12-27)
- A mode is a profile of the table's rows, and says whose gesture a shared row takes (N6, V11–V17, 2026-12-16)
- The page may time showing keys; only a press on a resting key wakes it on touch (T2, B20, 2026-12-16)
- A person makes modes; ours are presets (V134, 2026-12-23)
- Ludwig and the Pad share Rust cores (2026-12-12, confirmed 2026-12-19)
- Full screen keeps the keys; presenting hides them (V130, 2026-12-23)
- Full screen is a view command on F; Escape leaves it first (B21, 2026-12-12)
- Display settings are one record in `ops`; the keys rest and wake by it (L19, B20, 2026-12-12)
- A design stage is a preset of the project, chosen in its settings (L13, 2026-12-12)
- The mark: never black; red, blue or white by ground; a badge only beside the name (L12, 2026-12-12)
- Words the user reads (F14, H9, 2026-12-12)
- One key and one wash per group, in both programs (L14, 2026-12-12)
- Ludwig on the test site runs on the test kernel (P1, 2026-12-12; done with 2026-12-22)
- The file key heads the rail; a host gives the pad its close key (P5, P2, 2026-12-12)
- A public test site, rebuilt from main (P1, 2026-12-12)
- A symbol is drawn once and rendered hand or plain (L11, 2026-12-12)
- The command table and its lifecycle are a crate (W1, 2026-12-12)

## ART: [decisions/art.md](decisions/art.md)

- ART is a third kernel in a module of its own (V131, V135, 2026-12-23)
- Paint is worked out from the strokes; the document never holds pixels (A8, 2026-12-23)

## Agents: [decisions/agent.md](decisions/agent.md)

- The version of the commands is worked out from their table (3.2, V312, 2026-12-31)
- A refusal names the most that works, and an unknown command the nearest (LC6, 2026-12-25)
- The AI window asks, talks and remembers (N3.8, V178, 2026-12-24)
- An agent draws a step in one call (OC11f, V211, 2026-12-24)
- A solid goes with its outline: moved, copied and deleted with it (OC11d, V211, 2026-12-24)
- A solid takes along what was made for it alone (2.26, V415, V424, 2026-12-31)
- The house is played from a file of its calls (FH6, V151, 2026-12-24)
- G4, commands with one core: its receipt (V155, 2026-12-24)
- The AI window: no AI at first, a model on this computer, or another program (T5, T6, 2026-12-24)
- An agent reads a short list first, and a command's fields when it asks (X11, 2026-12-24)
- Every change can be made by hand and by a program (G4, V146, V155, 2026-12-24)
- An agent opens any sheet, and changes elsewhere wait for a yes (V104, V157, G4, 2026-12-24)
- The window goes along with the agent until the person's hand is on it (V166, 2026-12-24)
- Several rows are one step in one call, all or none (G4, 2026-12-24)
- A solid stands in many places by one call, and a long list is counted (FH5, 2026-12-24)
- The person answers an agent in the window, on the drawing itself (N3.7d, 2026-12-23)
- The open page holds the drawing; the program beside it only relays (V87, 2026-12-22)
- The direct loop and the owner's agent host over the same table (V7, 2026-12-15; answered 2026-12-16)
- Agents reach Ludwig through one tool table, served over stdio MCP first (V6, V7, 2026-12-15)
- An agent drives the 2D commands by references and batches, the hand by tools (D5, 2026-12-13)

## Issued drawings and files: [decisions/issue.md](decisions/issue.md)

- Pages are issued as one file, checked against the model (5.2, 2026-12-29)
- A drawing goes to other programs as DXF of the year 2000, in millimetres (D2, 2026-12-22)
- The page's files are written by a module of their own (2026-12-22)
- A title block is words on the sheet, and its strip is drawn from them (2026-12-22)
- What a page holds: one drawing, at a scale that fits its detail (V114a, V120, 2026-12-22)
- A page prints in a look: a ground rule and exceptions by layer or kind (V114b, V121, 2026-12-22)
- A level mark and a leader are dimensions with one point (F4, 2026-12-23)
- Ludwig 2D goes the shortest way to an issued drawing (V8–V10, 2026-12-15)

## Sketchbook data, geometry, formats and painting: [decisions/sketchbook.md](decisions/sketchbook.md)

- A dimension is one body: points with their constructions, followed in the writer (2026-12-16)
- The document is a crate of its own (V95, V30, 2026-12-22)
- A section hatch is a hatch with a section fill and arc edges (2026-12-16)
- One hatch clip: the pad's hatch goes through the material crate (2026-12-16)
- A reading row keeps nothing; the agent measures it (2026-12-16)
- The page's region search is a third module, asked through the page (2026-12-16)
- A transform rewrites a drafted path's coordinates; the pad's drag moves any item by its place (D6, 2026-12-13)
- Ludwig draws its 2D in the book, as exact paths; its tools are a second module (D2, 2026-12-13)
- Sketchbook: raw samples, whole-item versions, undo as new edits (2026-12-12)
- Sketchbook: a few drawing aids, vector fills, its own light hatch (2026-12-12); its own clip reversed as "One hatch clip"
- Sketch coordinates: a sheet stores its frame, the screen is derived (2026-12-12)
- Sketchbook: interaction lives in the crate, the browser only paints (2026-12-12); amended as "Ludwig Pad's module budget"
- Ludwig Pad reads and writes its JSON itself, and floats round-trip exactly (2026-12-12)
- Strokes are shaped in time, not in samples (2026-12-12)
- Ludwig Pad paints the sheets with WebGL2 (2026-12-12)
- Media are a table; a colour is not a medium (2026-12-12)
- Paper grain is one lattice texture; zooming out widens the threshold (2026-12-12)
- Pad layers are sheets of paper; the ground is derived (2026-12-12)
- Scale is a page property; the screen is calibrated, not guessed (2026-12-12)

## How the checks are built and run: [decisions/checks.md](decisions/checks.md)

- Every check in every round, at level 1, by one command (V350, 2026-12-29)
- Two lints hold the code's own rules (V403, 2026-12-31)

## Settings, one table for all of them: [decisions/settings.md](decisions/settings.md)

- One table for every setting (V259, V260, 2.9, 2026-12-31)

## How big the pages' modules may grow: [decisions/size.md](decisions/size.md)

- Ludwig Pad's module budget (V28, 2026-12-16)

## Pad tools, instruments and interaction: [decisions/pad.md](decisions/pad.md)

- The command line forgives, and its window keeps still (V322, 2026-12-28)
- In Sketch a mark never lands on a drawing (V267, V274, V278, ON5, 2026-12-27)
- A sketch over the model stays with the place it was looked at from (V274, V278, ON5 b, 2026-12-27)
- One window lists the sketches, the drawings and the layers (V268, V274, V276, ON3, 2026-12-27)
- One of a few is one switch, in every window (V279, 2026-12-27)
- The section hatch's material is a value on the hatch key, its choices a grid by group (V29, 2026-12-16)
- The small comments: what a person tried and expected (V155, SC1 to SC4, 2026-12-24)
- G6, one answer to what lies inside: its receipt (V155, 2026-12-24)
- G5, hand tools with one core: its receipt (V155, V163, 2026-12-24)
- Measure is a plain dimension in the pad (G4, 2026-12-12)
- Size and opacity by Alt + drag on the paper (C2, 2026-12-12)
- Circle hatch and window hatch take whole regions (H8, 2026-12-12)
- Match properties is a tool that gives a style mark by mark (H6, 2026-12-12)
- A hatch has an outline; pen changes are one type; the drawing values' keys follow common design editors (H10, A15, A9, 2026-12-12)
- A right click finishes or repeats in every mode; the keys rest only in the flow (B25, B26, V149, 2026-12-24)
- Opacity is a pen value; flow waits for the strip painter; the value keys come to the pointer (C6, C7, 2026-12-12)
- A sheet has an opacity; the paper is edited by hand on the sheet; pop-ups are one template (F12, F13, L18, 2026-12-12)
- A size is a number turned on a wheel (C3, 2026-12-12)
- The eraser has three ways and never takes ink outside what it marks; entries differ in kind, not value (B18, E4, H5, 2026-12-12)
- A window takes by the way it was dragged (A12, 2026-12-12)
- A pad draws only where the drawing shows (F9, 2026-12-12)
- Interaction: grouped tools show the last used; taps are a recognizer (2026-12-12)
- The pad hands you what you used last (2026-12-12)

## The instruments on the desk: [decisions/instruments.md](decisions/instruments.md)

- An instrument moves from its body and turns about a centre mark (D15, D16, D17, 2026-12-16)
- Round glasses and a cocktail glass: lenses drawn again, not copied (D10, D11, 2026-12-13)
- The protractor and the template come in sizes, set by a knob (D8, 2026-12-12)
- The eraser is drawn as a rubber block at its true width (D7, 2026-12-12)
- The instruments a size smaller, to fit a laptop screen at true size (D12, 2026-12-12)
- Drafting instruments lie on the desk; pose on the paper, size on the glass (2026-12-12)
