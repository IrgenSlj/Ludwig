// The clean pictures a program asks for (docs/AGENT.md): of a view of 3D, or of a drawing painted on a canvas that nobody sees.
// The window stays as it is.

import { h } from './dom.js';
import { Painter } from './paint.js';
import { picture } from './picture3d.js';
import { inSpace, named, offered, same } from './setup.js';

/** The number of the pad's view that only makes pictures: the window shows three others at most. */
const SITTER = 3;

export class Sitter {
  /** `windows` has the parts in sight, the solids and the pad. */
  constructor(windows) {
    this.windows = windows;
    this.sitting = Promise.resolve();
    this.painter = null;
  }

  /** A picture by a view's name, `w` by `h` px, in base64: a view of 3D as the person has it where it is in sight, else all of the
   * solids from there, or what is named (`about`, or the box `within`) alone; or a drawing, all of it or its part `within`. */
  async picture(name, [w, h], within, about) {
    const { s, now, solids, pad } = this.windows;
    const kept = () => this.windows.keptNames();
    const to = named(name, s, kept) ?? s.sheets.find((sh) => sh.name.toLowerCase() === name.toLowerCase());
    const sheet = to?.sheet ?? to?.id;
    if (sheet && (about !== undefined || within?.length === 6)) return { refused: { code: 'bad_arguments', message: 'a sheet has a part `within` four numbers: the lowest x and y, then the highest' } };
    if (sheet) return (this.sitting = this.sitting.catch(() => {}).then(() => this.drawing(sheet, w, h, within)));
    if (!to || !inSpace(to)) return { refused: { code: 'no_view', message: `a picture is of a sheet, by its id or name, or of a view of 3D: ${offered(s.views, kept())}` } };
    if (within?.length === 4) return { refused: { code: 'bad_arguments', message: 'a view of 3D has a part `within` six numbers: the lowest x, y and z, then the highest' } };
    const near = about ?? within;
    try {
      await solids.ready();
      if (near !== undefined && !solids.name(near)) return { refused: this.windows.nobody(near) };
      const view = now.parts.find((p) => same(p, to) && solids.views.includes(p) && p.by === solids.x);
      const dress = now.parts.find(inSpace)?.dress;
      return { picture: picture(solids, { ...(view ? { view } : { place: to.kept ?? to.place, dress }), near, ends: near === undefined ? pad.groundEnds().ends : [] }, w, h).toDataURL('image/png').split(',')[1] };
    } catch (e) {
      return { refused: { code: 'no_picture', message: e.message } };
    }
  }

  /** A drawing's picture: one at a time. */
  async drawing(sheet, width, height, within) {
    if (!this.painter) {
      this.painter = new Painter(h('canvas'));
      this.painter.pictures = this.windows.painter.pictures;
      this.painter.runs.slice = Infinity; // there is one frame
    }
    const { pad } = this.windows;
    const { painter } = this;
    for (const canvas of [painter.canvas, painter.off]) Object.assign(canvas, { width, height });
    if (!pad.paneShow(SITTER, sheet, width, height)) return { refused: { code: 'no_view', message: `no sheet ${sheet}` } };
    pad.paneFrame(SITTER, within);
    painter.setView(pad.paneView(SITTER));
    const scene = pad.paneScene(SITTER);
    if (scene.byteLength) painter.apply(scene);
    const dress = this.windows.now.parts.find((p) => p.sheet === sheet)?.dress; // as the person has it
    if (dress) await this.windows.solids.ready();
    this.windows.named(painter, SITTER, { sheet, dress, box: [0, 0, width, height] });
    painter.zero = null; // no picture has the cross at 0,0,0
    painter.frame();
    if (painter.pictures?.coming.size) {
      await painter.pictures.here();
      painter.again();
      painter.frame();
    }
    // The grain of the paper makes a PNG of it ten times as heavy.
    return { picture: painter.canvas.toDataURL('image/jpeg', 0.9).split(',')[1] };
  }
}
