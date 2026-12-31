# Decisions: The instruments on the desk

How the drafting instruments look, lie, turn and size. The index is [DECISIONS.md](../DECISIONS.md).

## A press held on the centre mark asks: draw, or move the centre (D21, 2026-12-27)

The owner, testing with a finger: the mark is hard to move, as the press draws there. An edge wins over the mark (D17),
so that a line can start on the zero. That stays; but a press on the mark now waits (`pad/ask.rs`). Moved or lifted
within 0.35 s it draws from where it went down, and nothing of the line is lost. Held still, it brings two keys above the
finger, "Draw" and "Move centre". Slid to or tapped, one stays lit until the next press, which does it: "Move centre"
from anywhere, so the finger need not cover the mark. A finger that slides over it and on moves the mark at once.

- **Rejected:** a mode for the mark (one more state to leave); a longer reach for the mark (a line could no longer
  start on the zero).
- In the same test: the drafting head's disc is 22 mm in radius, not 30, so it leaves the zero free, where its two
  rules' edges meet; the origin's cross on the paper is in the mark's red with dots at its ends, no cursor.

## An instrument begins at nine tenths of the view, and two fingers size it (D20, 2026-12-27)

The owner, testing on a tablet and a phone: two fingers should size an instrument as they turn it; one that is laid
out should begin scaled to 90 % of the screen, but those of a size of their own; beside the turn sign a size sign in
the same thin line, about the same centre. So the rule, the set squares and the drafting head come in sizes too (a
rule from 40 to 800 mm; the numbers are in `instrument/size.rs`), and what is sized on the glass is laid out filling
90 % of the view along the side it fills first, each time, until the person sizes it; then it keeps that size (`size`
without `fit` in the settings). A double tap on the size sign goes back to fitting.

- Two fingers size by the ratio of their distances, by whole mm, once it has changed by 8 %: less is the hand's own
  while it turns. The place on the instrument under them stays under them; a rule grows longer, never wider.
- The glasses and the cocktail glass keep one size (D18). The shape template begins at its true size, as its holes
  are sizes on paper; two fingers and its sign size it.
- **Amends** D8 (the knob is a sign, its range starts at 75 mm for the protractor) and **reverses** D12's "scaling
  the bodies with the screen": a rule 90 % of a phone is one that can be used there. Its ticks still read true.

## An instrument moves from its body and turns about a centre mark (D15, D16, D17, 2026-12-16)

The owner: no move key, just press anywhere and drag; the rotate key had become small, with a plus; rotation and
size should turn about a centre the person places; two-finger turn on touch stays. So the move key goes and a press
on the body moves the instrument (the drawing strip inside its edges still draws, D14). The grip shows a ring arrow
10 mm across at the size knob's line weight (1.15 px), in place of the cross. A centre mark, a cross 8 mm across with
a small circle, starts on the pivot. Select drags it anywhere, on or off the instrument, in instrument mm, so it
follows every move, turn and size. The grip's turn, the knob's size and the turn chip all go about it; a double tap
on it puts it back on the pivot. A drawing tool gives way: an edge or the protractor's ray centre wins over the
mark, so a stroke can start on the zero. The mark is kept with the desk (`centre`, written only when moved) and on
the shelf, and a sized instrument scales it with its form.

- **Replaces:** the placeable move and rotate handles (a double tap on a cross, a drag, Esc to finish), with their
  `move_at` and `rotate_at` settings; older settings still read, the two fields ignored.
- **Would reverse it:** a person who wants to move an instrument while a drawing tool is in hand and the body is
  all drawing strip, as on a narrow rule.
- **Size:** the pad 171,471 B gzip, 876 B smaller.

## Round glasses and a cocktail glass: lenses drawn again, not copied (D10, D11, 2026-12-13)

Two pad instruments of character lie on the desk beside the drafting set, each one fixed size and true on the paper
(amended 2026-12-16, D18: was on the glass, so a view zoom seemed to scale them; the owner wants one size beside
an A4).
The round glasses have black rims 5 mm thick round 46 mm lenses, an arched bridge (their grip) and rounded end
pieces with steel rivets, the bridge and end pieces as thick as the rims (amended 2026-12-16, D19: were a thinner
bridge and square hinge blocks, which did not match the round rims). The cocktail glass is seen from above, 110 mm across the rim: a clear rim round the drink, and an olive on a
steel pick leaning out over the rim (the olive is its grip). Each rim's outer edge holds a stroke to its circle. A
lens is data in the instrument's form (`Lens`: centre, radius, power, thick edge, tint, liquid) and a part of its own on
the wire (`Geom::Lens`, kind 7); the glasses' lenses enlarge 2 times inside a thick glass edge 4 mm wide (D19: were
1.6 times, with no edge; the owner asked for a thicker, more distorting lens), the drink 1.1 times under a straw
tint. Through the thick edge what lies beneath shows 0.7 times, so the picture breaks at the edge's inner line as it
does in a strong lens, under a deeper tint with a lit lip. The painter
fills a lens by drawing again what lies beneath it (the desk, every layer and the instruments below) through the
view scaled by the power about the lens's centre, clipped to the lens, then lays the tint, a darker rim and a glint
lit from the screen's top left. A press on a lens takes the instrument, as on its body. A pencil or pen stroke stops
where it meets a lens, and one begun on a lens (the pen while a finger holds the instrument) is void; a stroke held
to the instrument's own rim still runs inside it (amended 2026-12-16, D10: the owner chose "lens blocks"; a stroke
used to pass under a lens). The drink is a liquid lens, sent in a look of its own (`Look::Liquid`, 6): its glint
and a warm light thrown across its far side drift on a slow figure of eight, once round in 14 s, while its rim's
shade tilts the other way. The page draws the view again 15 times a second only while a liquid lies on the desk, and
never under reduced motion (amended 2026-12-16, D11: the owner chose a moving light; the light was still).

- **Rejected:** copying the screen's pixels into the lens and scaling them (blurred at 1.6 times, and it would show
  the instruments above it too); a lens you draw through (the pen would land where the sheet is, not where the lens
  shows it); a liquid that moves its picture (ripples redraw what lies beneath every frame); a light timed in Rust
  (the light only shows, so the page keeps its clock); the architects' names in the UI (open).
- **Would reverse it:** the redraw costing frames on a full sheet (the cull to the lens's box keeps it to what it
  shows; a thick edge draws it twice); the owner wanting to draw through the lens, or a
  stroke stopped at a lens feeling like a lost stroke; the drink's 15 redraws a second costing frames or battery on a
  full sheet (then draw only the lens's box).
- **Size:** 155,000 B gzip, up 2.3 KB.

## The protractor and the template come in sizes, set by a knob (D8, 2026-12-12)

The protractor and the shape template carry a size knob, a square dish beside the round grip (on the template, at
the other end of the grip's row). A drag on it resizes the instrument about its centre mark (amended 2026-12-16,
D17; was its pivot) by the pointer's distance from the mark, settling on the nearest size: the protractor at the common 100, 150, 180, 200, 250 and 300 mm
across, the template at 0.75, 1, 1.5 and 2 times its plate. With Alt it goes freely between the smallest and the
largest, the protractor by whole mm, the template by twentieths. A double tap on the knob brings the standard size
back (150 mm, the plate as made), as one on the grip brings it level. The size is read beside the knob while it is
dragged, and kept with the desk in the settings (`size`, written only when not 1) and on the shelf.

A resized instrument is remade from its form, not magnified: the protractor's dial and the template's holes grow,
while the engraving keeps its height and the margins their width, as on a larger real one, and the template's
figures read the holes' true size. The others keep one size (D12).

- **Rejected:** scaling the body as a picture (the lettering would grow with it, and the template's figures would
  lie); a size setting in a panel (the instrument is where the hand is).
- **Would reverse it:** the owner wanting other plates (a template of other shapes) rather than one plate in sizes.

## The eraser is drawn as a rubber block at its true width (D7, 2026-12-12)

The item and circle erasers show, at the pointer, a rubber block in a card sleeve leaning up and to the right
(`tool/look.rs`), drawn in the tool's draft in screen px so it reads the same at any zoom. Its round end is centred
on the pointer and is exactly as wide as what the eraser takes: the circle eraser's circle, or twice the item
eraser's reach. The item eraser's reach is 6 px (was 4), so its block (12 px across) can be seen beside the
pointer. The window eraser shows only its window. A finger that lifts leaves no block behind; a mouse or pen keeps
it where it hovers.

- **Rejected:** a cursor image (the client's cursor knows neither the zoom nor the width); a block of a fixed size
  for the item eraser (it would claim a width it does not take).

## The instruments a size smaller, to fit a laptop screen at true size (D12, 2026-12-12)

The rule, the set squares and the drafting head are sized on the glass, so a laid instrument is as large on the
screen as the real one. At the first sizes (rule 300 mm, 45° square 250 mm, 30/60° square 300 mm, head 300 and
200 mm) the rule and the 30/60° square were wider than a 13-inch laptop's drawing area (about 280 × 160 mm) and
the 45° square (177 mm legs) taller, so none lay whole in view. Each now takes the next common stock size down:
rule 200 mm, 45° square 200 mm on the hypotenuse (141 mm legs), 30/60° square 250 mm on the long leg (144 mm short
leg), all three inside that area; head 200 and 150 mm, which with its disc is still about 250 × 200 mm. The
protractor (150 mm) and the template (200 × 110 mm of paper) keep theirs as their standard size (D8).

- **Kept:** true size through the calibration, and the stock's naming: a 45° square by its hypotenuse, a 30/60°
  square by its long leg.
- **Rejected:** scaling the bodies with the screen (the rule would stop being a measure of the glass); a size
  setting per instrument (no request; one more value to keep).
- **Would reverse it:** the owner finding them too small on a large screen; then a size choice per instrument.

## Drafting instruments lie on the desk; pose on the paper, size on the glass (2026-12-12)

- **Decision:** the pad's instruments (rule, set squares, drafting head, protractor, shape template) are aids on a
  desk above the sheets, never items in the book. Their places are settings (`pad/prefs.rs`), so a pad hands back
  the desk as it was left. An instrument's place and angle are in sheet units; its body is sized in glass mm
  through the calibration, so a 200 mm rule is 200 mm on the screen at any zoom, and its ticks read drawing lengths
  at the sheet's scale. The template is the exception: its holes are paper sizes, so it is paper-sized. So are the
  round glasses and the cocktail glass (D18), which lie beside an A4 at their real size.
- The pen is captured only where a stroke starts: a press on paper within a band (12 px fine pointer, 20 px touch)
  of an edge holds the stroke to that instrument until it lifts, first to that edge and round a corner to the next;
  the stroke records the guides it followed. A press on a
  body moves the instrument without turning it; its grip turns it as finely as the hand goes, with a catch of 3 px at
  level and plumb, and by 15° with Shift (V297: it was held within 8°, and could not be laid on a line of a perspective);
  two fingers turn, move and size it (D20). A window or hole is paper. The desk takes a press only when no
  contact is active, so it never steals the press that lifts a latched pen.
- The compass is a tool that draws with the current medium (needle, open, set, swing; a tap lifts), shown as a bow
  compass up to 140 mm radius on the glass and a beam compass beyond. Shift (or straight mode) draws in 15° steps
  with the level and plumb hold and shows a rule along the line.
- Every instrument is data: body rings, edges, scales, a grip. One capture routine, one view builder and one
  painter path serve them all; the painter gets each coat with a look (acrylic, metal, engraving, mark) and no
  rules. Angles are unit vectors from closed-form and literal tables; readings use an own arctangent of + − × ÷ and
  √, so every target reads the same.
- **Why:** the owner's direction that the instruments come back as real drafting instruments that hand over what
  was used last; a stroke must stay on the paper line it was drawn along through any pan and zoom.
- **Rejected:** instruments as book items (they would print and merge as marks); sizing instruments in paper (a
  rule shrinks to nothing zoomed out); capture of another instrument, or of an edge that is not next, during a stroke (a line jumps between edges); summoning aids from
  the screen border, or cycling aids by tapping a grip (both claimed in a 2011 patent on multi-touch drawing aids).
- An instrument is picked from the Tools key like a tool, but it is laid on the desk (picked again, put away) and
  the tool in hand stays. Straight lines are the same kind of entry: on, every guided stroke runs on the quick rule
  without Shift; R toggles them. One lies out at a time, and the next takes its place (V155: before, they piled
  up). A fresh one is laid in the middle of the view; one put away comes back where it lay when that is in view, moved as
  little as shows it whole.
- **Round a corner (2.4, V280).** Only an edge that starts where the held one ends can take the line over, once the hand
  is 10 px along it (14 with a finger) and nearer to it: so a tremor at a sharp tip does not jump across, and a hand that
  runs on past the tip stays on its edge. The stroke stays one: it has its first guide, and for each corner the sample
  that stands on it and the guide after it (`turns`, left out of the file when there are none). Its ink is painted one
  edge at a time, since one outline over all of it breaks at a sharp tip.
- **Would reverse:** trials showing that a desk per sheet is needed.
