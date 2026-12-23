# Backlog ledger: the project, its sheets and files

Part of the [backlog](../BACKLOG.md): V93 on, the linked project, the modelling space, layers, blocks, sheets, printing and
exchange. It goes on from [engineering](engineering.md). The owner's messages are in `lab/research/owner-notes/verbatim.md`.

| ID | Work | Order |
| --- | --- | --- |
| V93 | Start on the recommendations; update the plan, then /clean; restart the conversation fresh; files under 1,000 lines; research the linked figure further and apply the best solution | Done 2026-12-22 up to the restart: the book is the project (DECISIONS), the plan and this ledger brought up to date; the longest hand-written file has 762 lines. The build starts in the next session |
| V94 | Review Ludwig as a whole: architecture, direction, features, clutter, research, concepts for the owner, what to change now | Done 2026-12-22: `lab/research/plan-review-2026-12-22`; V95 to V98 are the owner's answers |
| V95 | Split the document from the pad now | Done 2026-12-22: the crate `book` |
| V96 | A command that moves an edge of a shape; dimensions keep only measuring | Built 2026-12-22: Move edge, in Modify |
| V97 | Remove the specs of the earlier general program and keep the useful bits | Done 2026-12-22: 08, 09, 11, 12 and FEATURES gone, spec 07 and ARCHITECTURE cut to the book; precision, exchange and command rules kept |
| V98 | Text and DXF before curved solids and cuts | In PLAN, "Drawings that can leave" |
| V99 | Four suggestions from agora's review of all repositories (2026-12-22): programs left by a killed test run, the size of `target/`, six empty test programs, tests for the chat decoder | Done 2026-12-22: `draft open --until stdin-closes`, used by its tests; `target/debug` cleared; `test = false` in the six, with a guard; one table test of six cases |
| V100 | A page's DXF is checked with an independent reader; the reader of DXF is tried on two drawings of a real project (owner, 2026-12-22) | Done 2026-12-22: one fault found and fixed (a turned window); both drawings come in, their hatches and blocks counted. Blocks are D2e |
| V101 | A title block: a strip at the bottom right with studio, project, title, number, revision, date and drawn by, typed once; scale and paper size from the sheet (owner, 2026-12-22) | Built 2026-12-22 (D1b): in a sheet's settings, and by call; its look waits for the owner |
| V102 | Lettering for Greek, German, French, Italian and Spanish; then any language, with a small fonts manager where a person installs their own (owner, 2026-12-22) | The five languages built 2026-12-22 (D1c); any language and the fonts manager in PLAN, D1d. A person's font only fills in labels our lettering can't write (owner, 2026-12-22) |
| V103 | Text on a page takes the nearest standard height: 1.8, 2.5, 3.5, 5, 7 or 10 mm; the pad's sketches keep theirs (owner, 2026-12-22) | Done 2026-12-22: by hand and for a call's dimension; a call's own height for a text stays as given |
| V104 | An agent beside the hand may propose a change on another sheet, if the proposal names the sheet and the person's yes decides (owner, 2026-12-22) | In PLAN, with the agent's panel |
| V105 | A drawing keeps its address and token for an agent between runs, in the person's own settings, never in the book (owner, 2026-12-22) | In PLAN, N3.7e |
| V106 | Sharpen the progress so far and the plan (owner, 2026-12-22) | Done 2026-12-22: `lab/research/plan-review-2026-12-22b`; a real drawing comes before cuts and own fonts (PLAN, R1 to R3); symbols wait for the owner |
| V107 | Ludwig's 2D and 3D are one endless modelling space with its origin at 0,0,0; drawing sets and printable sheets have a section of their own; the space looks simple and grounded, with no grid and no technical axes (owner, 2026-12-22) | Decided ("One modelling space, and the sheets apart"); M1 done 2026-12-22; the look in PLAN, M2 |
| V108 | The pad always has sheets and traces, as one needs something to draw on (owner, 2026-12-22) | As built; kept by the same decision |
| V109 | Blocks, drawn once and placed many times; families, blocks with relations, variations and values; groups that tie items of several layers for a while; or something better for work with an agent (owner, 2026-12-22) | Blocks built 2026-12-22 (R3), DXF both ways; groups built 2026-12-22 (R4); families built 2026-12-22 (R5, V111) |
| V110 | The modelling space's look: a small ink cross at 0,0,0; no ground, only a soft shade under the solids (owner, 2026-12-22, from a picture) | Done 2026-12-22 (M2) |
| V111 | Families are blocks with named values; research them before they are built (owner, 2026-12-22) | Yes; researched 2026-12-22 (`lab/research/blocks-and-families`); built 2026-12-22 (R5), by hand and by call. The guess from examples is R5b |
| V112 | Research the layering system for Ludwig: it is hard to make one that is not what they always are (owner, 2026-12-22) | Researched 2026-12-22 (`lab/research/layers`); decided in V113 |
| V113 | Layers in Ludwig, under the key where the pad has its sheets, each with kind, look and visibility as options inside it (owner, 2026-12-22) | Done 2026-12-22: R2a, R2b and, for DXF, R2c |
| V114 | Yes to taking the two real drawings to issued pages (owner, 2026-12-22) | Done 2026-12-22, R2d: both left as PDF and DXF at 1:100; what was missing is V114a to V114e |
| V114a | A view shows part of a figure: "yes of course" (found in R2d; owner, 2026-12-22) | Done 2026-12-22, P0: a box dragged over a placed view, or `within` in the call; cut at its edge on screen, in PDF, SVG and DXF |
| V114b | How a page prints: black, grey or as drawn, with exceptions (found in R2d; owner, 2026-12-22) | Researched (`lab/research/print-looks`); the owner said build it. P1 and P2 done 2026-12-22 (the look, the call, the settings); P3 in PLAN |
| V114c | Solid areas leave in a DXF file (found in R2d) | Done 2026-12-22: all 20 are in the pages' files, as an independent reader has them, within 0.04 % of the PDF, which draws arcs in chords |
| V114d | A new sheet in Ludwig has a paper size from the start (found in R2d) | Done 2026-12-22: A3, lying, or the size last given to a page; endless only when told |
| V114e | An agent can place a view without guessing (found in R2d) | Done 2026-12-22: `inspect` gives each page's lower left and upper right corner |
| V115 | Work alone through all decided tasks; no careless or uninformed work; research where it helps and sharpen often (owner, 2026-12-22) | Standing rule for the steps in PLAN |
| V116 | Stop when it makes sense (owner, 2026-12-22) | Standing rule beside V115 |
| V117 | Yes to a size limit of 288 KiB for the pad, brought down to the measured size after families; go on (owner, 2026-12-22) | Done 2026-12-22; the size pass is done 2026-12-22, and the limit set down to 296 KiB |
| V118 | How much work is left in the 3D kernel (owner, 2026-12-22) | Answered 2026-12-22 by stage, S1b to K6; the order in PLAN stays unless the owner changes it |
| V119 | Match properties passes the layer in Ludwig, not in the pad (owner, 2026-12-22) | Done 2026-12-22, R2b |
| V120 | Each plan or section on a page of its own, at 1:100 or at most 1:50, on A4 or A3; the practice of scale, paper and detail is to be detailed later (owner, 2026-12-22) | Pages made 2026-12-22: nine, from the two real drawings. The table of scales is in the decision "What a page holds"; the rest waits for the owner |
| V121 | Keep plot styles by layer as the backbone, and find easier, more contemporary ways that agents can run: templates, exceptions, small automations; research it (owner, 2026-12-22) | Researched 2026-12-22, `lab/research/print-looks`; "build it", with new pages in black. P1 to P3 done 2026-12-22 |
| V122 | Yes to a size limit of 448 KiB for the drafting module, brought down to the measured size after families (owner, 2026-12-22) | Done 2026-12-22; the size pass is done 2026-12-22, and the limit stays 448 KiB, 1 % over what is measured |
| V123 | Finish what is planned before testing the look and the use; sharpen the plan to go faster without loss of quality, by grouping steps that share work, tests and resources (owner, 2026-12-22) | Six groups in PLAN, "The order"; the owner tests after group 4. 3D is not moved ahead: no part needs a cut yet |
| V124 | Review the development plan to make it faster, then carry it out alone, as a senior 3D and Rust engineer (owner, 2026-12-22, with `/init`) | Reviewed 2026-12-22: the order holds, the checks and the grouping are quicker (PLAN, "Checked again for speed"). Building goes on in PLAN |
| V125 | 2D and 3D each take the whole window and show the same project. 2D is worked from its set views (plans, sections, elevations, by kind of project and phase); 3D is more spacious, made for eye-level, top-down and bird's-eye views; each mode has its own keys (owner, 2026-12-23) | Decided ("2D and 3D each have the whole window"); in PLAN, W1 and W2 |
| V126 | Either mode can split its window in two to four or more, and the person sets up what each part shows for the work at hand (owner, 2026-12-23) | In PLAN, W3; researched and designed before it is built |
| V127 | Get the basics right and simple, then build smart workflows on top (owner, 2026-12-23) | The rule for W1 to W3: plain windows and views first; ready-made set-ups by project and phase only after them |
