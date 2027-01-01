/** The colour of what is picked, the same in every view (V433), as a shader takes it: `--pad-focus` of the tokens and `paint::SELECT` of the
 * drawing module. A test holds the three to one value (crates/qualify, `views.rs`). */
export const PICKED = [0x32, 0x66, 0xc4].map((part) => part / 255).concat(1);
