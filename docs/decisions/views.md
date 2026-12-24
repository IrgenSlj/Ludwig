# Decisions: views of the building

Sections, elevations and floor plans, which the engine draws from the solids, and what a view shows and how it opens.
The index is [DECISIONS.md](../DECISIONS.md).

## A view is one record (V155, G1, 2026-12-24)

- **Decision (the owner's plan of seven groups):** a section, an elevation and a floor plan are one thing: a plane, which is where the view looks
  from and where it cuts, and `Shows`, which says what is drawn: what lies beyond the cut, and the lines hidden there. The engine reads
  those alone. What a view is called says only where it is listed.
- **Decided without the owner:** the record stands on the sheet, not in the name of its anchor. An older file named its views `section:`,
  `elevation:` and `floor:`; the reader turns each into the record of what it drew, so an old book opens as it was.
- **What a new one shows (PLAN G1):** a section shows what lies beyond its cut, thin; hidden lines are off everywhere. Each is switched in the
  view itself, under the view key, or by the row `view` with `beyond` and `hidden_lines`. Hidden lines lie beyond the cut, so they come
  and go with it. An elevation is what lies beyond its line, so it has the one switch.
- **What begins at the plane is seen, not cut,** as in an elevation. A section drawn along a wall's face showed the wall as cut before; it
  does so still when it shows its cut alone.
- **Decided without the owner:** a section in an older file keeps showing its cut alone, and an elevation its hidden lines, until someone
  switches them. The layer "Hidden lines" comes with the first view that shows them, not with the first elevation.
- **Where what lies beyond can't be drawn** (a ring seen at a slant) the cut stays, and the notice says "shows only its cut" and why.
- **Speed:** the kernel keeps the views it drew and finds again only the lines over what changed. Four views of the Farnsworth House
  follow a change in 47 ms, 725 ms before (commit "After a change a view finds again only the lines that lie over it").
- **Rejected:** a camera record beside the sheet's own plane: the same plane would be written twice.
- **Evidence:** `a_view_of_an_older_file_shows_what_it_showed` (book), `what_a_view_is_called_changes_no_line_of_it` and
  `a_section_keeps_its_cut_when_what_lies_beyond_cannot_be_drawn` (engine), `kept_view.rs` (drafting), `villa.rs` (cli), `seen/scene.rs`
  (kernel), `tools/pad-check/{section,elevation}.mjs`.

## A floor plan is cut from the solids (X12, V145, 2026-12-24)

- **Decision (owner, 2026-12-23):** a view of its own at a chosen height, which follows the solids; the drawn outlines stay.
- It is a section whose plane lies level, so the engine fills it with the same code, and it goes on a page and takes dimensions as one does.
- **Decided without the owner:** the height counts from the figure in hand, 1000 mm until said otherwise; what lies below the cut is drawn
  thin, and what is hidden isn't drawn; it is refused on a page, on another cut and in a book without parts.
- **Evidence:** `floor_plans.rs` (engine), `floor_plan.rs` (drafting), `tools/pad-check/floor-plan.mjs`.

## An elevation is seen from a line of the plan (K4, V137, 2026-12-23)

- **Decision.** Two picks on a figure name an upright plane and a third the side to look at, as for a section; a program gives the line alone.
  The engine fills the figure with the lines of the parts behind that plane, exact lines and arcs, seen or hidden. It follows the
  drawing, is held against a change by hand, and is shown by a page at 1:N, as a section is (decision "A section is a figure the engine fills").
- **A part the line goes through is cut,** and what lies before the line is left out. A line along a part's own face only touches it.
- **Names.** Each line is named by its part and the faces it lies between, and runs from its left or lower end, so what is measured on it
  stays when the drawing moves.
- **Looks.** What is cut 0.50 mm, what is seen 0.25 mm, what is hidden 0.13 mm and dashed. Hidden lines are off until they
  are switched on in a view (decision "A view is one record"); then they have the layer "Hidden lines", one for the project.
- **Width in its own figure.** The lines of sections and elevations are as wide there as on paper at the finest standard scale at which the
  whole is within 150 mm. They were 0.50 mm of the model before, which nobody sees on a house. A page keeps their own width.
- **At a slant (F3):** ellipses for circles, a cone's two sides, a ball's outline. **Refused by name:** a ring.
- **Evidence:** `crates/kernel/tests/kernel/seen.rs` and `seen_round.rs`, `crates/engine/tests/engine/elevations.rs`, `tools/pad-check/elevation.mjs`.
- **Rejected:** the four sides of the model given at once (a plan at an angle has other sides, and each costs its lines in the book); lines
  taken from the 3D view's triangles (no arcs, and no names to measure on).
- **Would reverse:** a model whose lines are too many to keep in the book.

## A section is a figure the engine fills (S1b, 2026-12-22)

- **Status:** built 2026-12-22, by hand and by call, in the page and over a saved book.
- **Decision.** A section is a figure whose plane is the cutting plane. It is as wide as the model: a view's part (`within`) shows
  less of it. The engine cuts the parts by that plane exactly, and the lines are kept in the book as ordinary paths. So a page at
  1:N, a dimension, the PDF and the DXF read them as any other line, and a reader without an engine still has them.
- **It follows the drawing.** A host with an engine gives its session a follower. After each change the engine cuts again, in the same
  step and the same revision, so one undo takes the drawing and its section back. The page's 3D module comes for this when a
  book has a section, with 3D closed or open; while it is on its way the old cut stays, and it is brought up when the module is there. A line that is still there keeps its look, its layer, its group and the names of its spans,
  so what is measured on it goes on.
- **Not by hand.** No edit moves, reshapes or deletes a cut line, and no edit makes one: only the host hands in what the engine cut.
  What a person draws beside the lines is theirs.
- **The side.** The line runs from its first point to its second, and the section is seen from the right of it, x along the line and y up. It
  shows what lies on the plane and to the left of it.
- **No stale line.** Where the engine can't cut exactly (a slant through a ring), the section is empty and says why.
- **Since G1** it also shows what lies beyond its cut (decision "A view is one record").
- **Not yet:** the line of the section is not marked on the figure it was cut from, and a cut has no hatch, as a part has no material yet.
- **Rejected:** the cut made when a page is painted (the pad, the CLI and the files would each need the engine, and a dimension would have
  nothing to stand on); a view that holds the plane (two views of one section would be two sections).
- **Would reverse:** a model whose cuts are too large to keep in the book.
