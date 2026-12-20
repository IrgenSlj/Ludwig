export const mmPerPoint = 25.4 / 72;

// Read the page dictionary of the issued single-page PDF. The viewport and its number formats are inline.
export const calibration = (source) => {
  const page = [...source.matchAll(/^\d+ \d+ obj\r?\n([\s\S]*?)^endobj\b/gm)]
    .map(match => match[1]).find(body => /\/Type\s+\/Page\b/.test(body.split(/\bstream\r?\n/, 1)[0]));
  const viewport = page?.match(/\/VP\s*\[\s*<<([\s\S]*)>>\s*\]\s*>>\s*$/)?.[1];
  if (!viewport || !/\/Type\s+\/Viewport\b/.test(viewport)) return null;
  const bbox = viewport.match(/\/BBox\s*\[([^\]]+)\]/)?.[1].trim().split(/\s+/).map(Number);
  const measure = viewport.match(/\/Measure\s*<<([\s\S]*)>>\s*$/)?.[1];
  if (bbox?.length !== 4 || !bbox.every(Number.isFinite) || !/\/Subtype\s+\/RL\b/.test(measure ?? '')) return null;
  const format = key => measure.match(new RegExp(String.raw`/${key}\s*\[\s*<<\s*/Type\s+/NumberFormat\s+/U\s*\(mm\)\s+/C\s+([\d.]+)\s*>>\s*\]`));
  const x = format('X'), d = format('D');
  if (!x || !d || !(Number(x[1]) > 0) || !(Number(d[1]) > 0)) return null;
  return { bbox, modelMmPerPaperMm: Number(x[1]) * Number(d[1]) / mmPerPoint, x };
};
