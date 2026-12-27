// What every part of the pad check shares: the budgets and the list of failed checks.

// docs/DECISIONS.md, "Ludwig Pad's module budget": the input and load times are the gates; the size ceilings only
// catch unusual growth, such as a stray dependency (owner, 2026-12-16). 392 to 394 KiB for the size wheel (V185): 402,135 bytes; 395 since a tool can show what it does in the model (OC18b): 403,610; 399 since a figure draws the whole of a bar (OC18d): 407,900; 404 KiB, and 1,064 raw, with Send to back and words from elsewhere (A2): 411,729 and 1,083,674; 408 and 1,072 since a book has a grid (V228): 414,055 and 1,093,669; 1,096 raw since several steps are typed in one go and Esc keeps a line (T2, T3): 1,105,451; 416 since a dash has lengths of its own (V240): 422,020. 420 since a part may go along a path (OC15d): 425,996. 1,100 raw since a view asks no curve twice (X24): 1,122,625. 424 and 1,112 since a sketch lies over what one sees (ON5): 431,022 and 1,131,958. 428 and 1,116 since instruments fit the view and two fingers size them (D20): 434,070 and 1,139,747.
export const BUDGET = { rawBytes: 1116 * 1024, gzipBytes: 428 * 1024, inputP99Ms: 1, loadMs: 1500 };
/** Ludwig's 2D module: 602,405 bytes with the typed commands, 614,417 since every tool says itself what it wants and what can be set of it, which the page said before (V150, 2026-12-24), 633,784 since views have titles and lay themselves out on a page (V160, V161), 650,887 since parts have a material, a number and a level, one question finds them, and a cut is hatched (G2), 702,889 with bars between points in space (OC15a), 709,337 since solids are moved, copied and turned (OC10a), 725,616 with the zoom keys (OC5) and one place of a solid taken alone (OC18a), 730,356 since places are taken in 3D (OC18b), 741,730 since a figure draws the whole of a bar (OC18d), 767,017 with the layer commands by pointing (V226; 758,857 before them), 771,091 since a drag trims all it crosses, 784,936 with the building's grid by call (V228; 777,279 before it), 791,817 with the grid by hand, 796,989 since what stands on a line goes along, 799,838 with a solid on every crossing, 814,098 with the properties window (G6b; 806,473 before it), 821,445 since things are chosen by what they are (G7b; 816,527 before it), 840,369 since a floor takes along what stands on it (G8b; 832,559 before it), 844,502 with several grids (G8), 853,497 since a grid or a copy of a block is built again from its pieces (G10; 846,075 before it), 865,676 with stairs and arrays that rise (OC15b, OC15c; 853,497 before them), 905,638 since a command names its marks in 3D (DS11), 913,505 with a stair's landing and winders (OC15c2; 905,888 before them), 923,952 since Sketch lays its sheets itself (ON5 a), 925,602 with those over the model (ON5 b). */
export const DRAFTING_GZIP = 908 * 1024;
/** The analysis module (docs/PLANE.md 11.4a). */
export const ANALYSIS_GZIP = 80 * 1024;
/** The files module, which comes after first paint: 165,141 bytes since it reads DXF hatches (2026-12-22), 229,525 with its leaders (F4), 246,175 with ART's looks to print (A5), 297,961 since it moves a laser's cuts by half the beam (A6), 311,319 on CI since curves are met by parts (X17), 323,630 since a hidden layer hides its solids (V227), 327,738 since a round corner knows it is one (T1), 336,125 since a part may go along a path (OC15d). */
export const FILES_GZIP = 332 * 1024;
/** The 3D module, which comes when 3D is first opened: 132,151 bytes when it was built (2026-12-22), 345,639 since it hollows, rounds and cuts edges, 368,064 since its edges may be ellipses (2026-12-23), 386,091 since a view finds again only what changed of a body (VC1), 397,323 since a view has a look of its own (VC2, 2026-12-24), 403,554 since it says what lies under the pointer (OC18b), 410,160 since a line's dash has lengths of its own (T9). 424,200 since it carries an outline along a path (OC15d), 437,317 since a face may rise as it turns (OC15e a), 444,717 since any plane cuts such a face and a ring (OC15e b), 459,440 since a view asks no curve twice and a proposal waits for no view (X24; 458,412 before), 464,162 since a view is looked through again from the frame of a sketch (ON5 b); 500 KiB by the owner (V276). */
export const SOLID_GZIP = 500 * 1024;
export const fails = [];
export const check = (ok, what) => ok || fails.push(what);
// A part that stops says what had failed before: it is often why (2026-12-23).
process.on('uncaughtExceptionMonitor', () => fails.length && console.error('failed before it stopped:', fails));
// A part run on its own says what failed too; all together, pad-check.mjs has said it already.
process.on('exit', (code) => {
  if (fails.length && !code) {
    console.error(fails);
    process.exitCode = 1;
  }
});
