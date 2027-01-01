// A digest of a picture's bytes (32-bit FNV-1a): enough to tell two decodes apart. Pure.
export function digest(bytes) {
  let hash = 0x811c9dc5;
  for (const byte of bytes) hash = Math.imul(hash ^ byte, 0x01000193);
  return hash >>> 0;
}
