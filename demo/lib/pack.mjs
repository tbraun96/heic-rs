// The ride's pictures in one file, so that the page makes one request instead of ninety. Pure.
// Little-endian u32s: the number of pictures, then each picture's length; then the pictures.

export function joinPack(pictures) {
  const head = 4 * (pictures.length + 1);
  const out = new Uint8Array(pictures.reduce((sum, p) => sum + p.length, head));
  const view = new DataView(out.buffer);
  view.setUint32(0, pictures.length, true);
  let at = head;
  pictures.forEach((p, i) => {
    view.setUint32(4 * (i + 1), p.length, true);
    out.set(p, at);
    at += p.length;
  });
  return out;
}

/** The pictures as views into `bytes`. Throws unless the pack is whole, to the byte. */
export function splitPack(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const count = bytes.length < 4 ? 0 : view.getUint32(0, true);
  const head = 4 * (count + 1);
  if (count === 0 || bytes.length < head) throw new Error('the pictures did not arrive whole');
  const pictures = [];
  let at = head;
  for (let i = 0; i < count; i++) {
    const length = view.getUint32(4 * (i + 1), true);
    pictures.push(bytes.subarray(at, at + length));
    at += length;
  }
  if (at !== bytes.length) throw new Error('the pictures did not arrive whole');
  return pictures;
}
