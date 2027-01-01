// The one message protocol both decoder workers speak.
// In:  { bytes: Uint8Array, wantPixels: boolean, fresh: boolean, wantBitmap?: boolean, canvas?: OffscreenCanvas }
// Out: { ok: true, startMs, decodeMs, width, height, rgba?, bitmap? } or { ok: false, error }
// startMs is the decoder's download + compile + start-up inside the worker, paid on the first
// message only (0 afterwards); decodeMs is HEIC bytes to RGBA pixels in JavaScript memory.
// `fresh` (read on the first message) makes the decoder bypass the HTTP cache, so a cold run
// downloads it again; `canvas`, when given, is painted with the pixels after the timing ends;
// `wantBitmap` returns them as an ImageBitmap, also made after the timing ends.

export function serve(load) {
  let decoder = null;
  self.onmessage = async ({ data }) => {
    try {
      let startMs = 0;
      if (!decoder) {
        const t0 = performance.now();
        decoder = await load(freshQuery(data.fresh));
        startMs = performance.now() - t0;
      }
      const t1 = performance.now();
      const { width, height, rgba } = await decoder(data.bytes);
      const decodeMs = performance.now() - t1;
      if (data.canvas) await paint(data.canvas, width, height, rgba);
      const reply = { ok: true, startMs, decodeMs, width, height };
      if (data.wantPixels) {
        reply.rgba = rgba;
        self.postMessage(reply, [rgba.buffer]);
      } else if (data.wantBitmap) {
        reply.bitmap = await createImageBitmap(imageData(width, height, rgba));
        self.postMessage(reply, [reply.bitmap]);
      } else {
        self.postMessage(reply);
      }
    } catch (error) {
      self.postMessage({ ok: false, error: String(error?.message ?? error) });
    }
  };
}

// A query string no cache has seen, or none.
function freshQuery(fresh) {
  return fresh ? `?fresh=${Date.now().toString(36)}${Math.random().toString(36).slice(2)}` : '';
}

// An OffscreenCanvas from transferControlToOffscreen() shows its pixels at the worker's next
// frame; the reply waits for it, so the page can end the worker without losing the picture.
function paint(canvas, width, height, rgba) {
  canvas.width = width;
  canvas.height = height;
  canvas.getContext('2d').putImageData(imageData(width, height, rgba), 0, 0);
  return new Promise((resolve) => (self.requestAnimationFrame ?? setTimeout)(() => resolve()));
}

function imageData(width, height, rgba) {
  return new ImageData(new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength), width, height);
}
