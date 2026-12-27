// The scripts that a page loads by itself: the one it names and all that they import, each once, those it needs first in front.

/** `read(name)` gives a script's text. What is asked for later, by `import()`, is not among them. */
export function scripts(read, entry) {
  const found = [entry];
  // The list grows as it is walked.
  for (const name of found) {
    for (const [, one] of read(name).matchAll(/^(?:(?:import|export)\b[^;'"]*?\bfrom|import)\s*['"]\.\/([\w-]+\.js)['"]/gm)) {
      if (!found.includes(one)) found.push(one);
    }
  }
  return found;
}
