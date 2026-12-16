// What every part of the pad check shares: the budgets and the list of failed checks.

// docs/DECISIONS.md, "Ludwig Pad's module budget" (177 KiB gzip is temporary, until the size pass P1) and "Ludwig Pad reads and writes its JSON itself".
export const BUDGET = { rawBytes: 512 * 1024, gzipBytes: 177 * 1024, inputP99Ms: 1, loadMs: 1500 };
// The drafting module's gzip ceiling, set at the M2 review and looked at again after each milestone (docs/PLANE.md);
// 254 KiB follows the pad's V26 raise and the section hatch's catalogue until the size pass P1.
export const DRAFTING_GZIP = 254 * 1024;
// The analysis module's, set when the region work left the drafting module (docs/PLANE.md 11.4a).
export const ANALYSIS_GZIP = 52 * 1024;
export const fails = [];
export const check = (ok, what) => ok || fails.push(what);
