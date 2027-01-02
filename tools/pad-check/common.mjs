// What every part of the pad check shares: the budgets and the list of failed checks.

// docs/DECISIONS.md, "Ludwig Pad's module budget": the input and load times are the gates; the size ceilings only
// catch unusual growth, such as a stray dependency (owner, 2026-12-16).
export const BUDGET = { inputP99Ms: 1, loadMs: 1500 };
/** Ludwig's 2D module, the one that loads first. A raise gives its reason in the commit (docs/decisions/size.md). */
export const DRAFTING_GZIP = 1472 * 1024;
/** The analysis module. */
export const ANALYSIS_GZIP = 84 * 1024;
/** The files module, which comes when a file is first read or written. */
export const FILES_GZIP = 530 * 1024;
/** The 3D module, which comes when 3D is first opened. */
export const SOLID_GZIP = 760 * 1024; // 734 since unlike round bars cross and a cone is cut at any slant (6.11); 703 since only what changed comes in, and lines go out as numbers (10.3); 674 of them since the kernel is built for speed (10.8), 640 before
/** The paint module, which comes after the first paint. */
export const PAINT_GZIP = 80 * 1024; // the spray can (7.2) added 5 KB to 64, oil and the knife (7.5) 4, the ink brushes (7.3) 3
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
