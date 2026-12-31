# Decisions: settings

## One table for every setting (V259, V260, 2.9, 2026-12-31)

- **The table:** `ludwig_ops::settings` has one row for each value a person can set: its id, name and group, other words for
  it, one line on what it does, what it can be, who may change it, and where it stands in the record of what is kept. The line, the agents, and later
  the window and its search read these rows, so nothing can be set in one place and be unknown in another.
- **What is kept and is no setting has its reason** in the same file (`KEPT`): where one was, what is set beside a tool, what is kept and not drawn yet.
  A test walks the whole record: a value with neither a row nor a reason fails it.
- **No code for one row.** A value is read and written by its place in the record (`pad/cockpit.rs`), and the record applies as it does when it is
  loaded. A new setting is a line of the table.
- **Typed:** `set double tap 800`, `set double tap` for how it stands and what it takes, `set double tap reset`, and `set` alone for all that is not as at
  first. A person's old habit of naming a value to change it works here too.
- **An agent sets all but the person's own limits:** when it must ask is `Who::Person`, refused by name. What it did set is told in the command line,
  and *reset* takes it back. It is no step of the drawing, so undo does not touch it.
- **What the page kept for itself** stands in the table too: the letters under the keys, how the scale bar looks and how long it is, whether a page from
  2D is as if drawn with plot instruments. The page moves what a browser kept before into the record once. The step of the colour window is where one was,
  as are the places and folds of windows and the line's own pane: the page keeps those, and they are no settings.
- **Cost:** the first 20 settings with their words, 5.2 KB of the drawing's module; the four of the page 0.8 KB.
