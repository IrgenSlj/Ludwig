// How large a picture is on paper: its px by how many of them lie on an inch, and that number written into its file, so that another program lays it as large.

const MM = 25.4;
/** What a printer can use: a draft, print, and fine lines. */
export const INCHES = [150, 300, 600];
/** The longer side of what goes to the printer, px: 300 to the inch on A3 within its margins, so finer on a smaller sheet. */
export const PLOTTED = Math.round(((420 - 16) / MM) * 300);

/** So many mm are so many px, and back. */
export const pxOf = (mm, inch) => Math.round((mm / MM) * inch);
export const mmOf = (px, inch) => Math.round((px / inch) * MM);

/** The check that a PNG wants after each of its pieces. */
function sumOf(bytes) {
  let sum = -1;
  for (const byte of bytes) {
    sum ^= byte;
    for (let i = 0; i < 8; i++) sum = (sum >>> 1) ^ (sum & 1 ? 0xedb88320 : 0);
  }
  return ~sum >>> 0;
}

/** The PNG with so many px to the inch said in it, right after its head, which is always as long. */
export async function atInches(png, inch) {
  const HEAD = 33;
  const piece = new DataView(new ArrayBuffer(21));
  piece.setUint32(0, 9);
  for (const [i, c] of [...'pHYs'].entries()) piece.setUint8(4 + i, c.charCodeAt(0));
  const metre = Math.round((inch * 1000) / MM);
  piece.setUint32(8, metre);
  piece.setUint32(12, metre);
  piece.setUint8(16, 1);
  piece.setUint32(17, sumOf(new Uint8Array(piece.buffer, 4, 13)));
  return new Blob([png.slice(0, HEAD), piece, png.slice(HEAD)], { type: png.type });
}
