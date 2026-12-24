// What the C library of the game asks of a system. There are no files: only a clock and a place to
// write errors to.
let memory;
export const useMemory = (new_) => {
  memory = new_;
};
const view = () => new DataView(memory.buffer);
const BAD_FILE = 8;

export const environ_sizes_get = (count, size) => {
  view().setUint32(count, 0, true);
  view().setUint32(size, 0, true);
  return 0;
};
export const environ_get = () => 0;
export const clock_time_get = (id, _precision, out) => {
  const now = id === 0 ? Date.now() : performance.now();
  view().setBigUint64(out, BigInt(Math.round(now * 1e6)), true);
  return 0;
};
export const random_get = (at, length) => {
  const all = new Uint8Array(memory.buffer, at, length);
  // Browsers give no more at a time.
  for (let from = 0; from < length; from += 65536) {
    crypto.getRandomValues(all.subarray(from, from + 65536));
  }
  return 0;
};
export const fd_write = (_file, pieces, count, written) => {
  let total = 0;
  let text = "";
  for (let i = 0; i < count; i++) {
    const at = view().getUint32(pieces + i * 8, true);
    const length = view().getUint32(pieces + i * 8 + 4, true);
    text += new TextDecoder().decode(new Uint8Array(memory.buffer, at, length));
    total += length;
  }
  console.warn(text);
  view().setUint32(written, total, true);
  return 0;
};
export const fd_close = () => BAD_FILE;
export const fd_seek = () => BAD_FILE;
export const fd_read = () => BAD_FILE;
export const fd_fdstat_get = () => BAD_FILE;
export const proc_exit = (code) => {
  throw new WebAssembly.RuntimeError(`the program ended with ${code}`);
};
