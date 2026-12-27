// What the browser keeps for a page is shared by all pages of one address. A copy of Ludwig that stands beside another (a trial)
// says so in its first line, `<html data-apart="trial">`, and keeps everything under names of its own.

const APART = globalThis.document?.documentElement?.dataset?.apart;

/** The name under which this copy keeps a value or a database. */
export const ours = (name) => (APART ? `${APART}.${name}` : name);
