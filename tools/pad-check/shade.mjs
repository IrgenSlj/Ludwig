import { on, until } from './page.mjs';

/** From here on the 3D of a tab has all of its shade at once, however slow this machine is; else a slow one counts it when no hand moves. */
export const shaded = async (tab) => {
  await until(tab, () => Boolean(window.pad.solids.brush?.pace), Boolean, 'the brush of 3D is there');
  await on(tab, () => {
    const { solids } = window.pad;
    solids.brush.pace.whole = true;
    solids.paint();
  });
};
