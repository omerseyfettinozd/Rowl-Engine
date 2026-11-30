// Luau'nun C çalışma zamanının istediği WASI işlevlerinin en küçük karşılığı.
// Dosya sistemi yok: yalnız konsola yazma ve saat.
let memory;
globalThis.__wasiSetMemory = (m) => { memory = m; };
const view = () => new DataView(memory.buffer);
const BADF = 8;
export const environ_sizes_get = (count, size) => { view().setUint32(count, 0, true); view().setUint32(size, 0, true); return 0; };
export const environ_get = () => 0;
export const clock_time_get = (_id, _precision, out) => { view().setBigUint64(out, BigInt(Math.round(performance.now() * 1e6)), true); return 0; };
export const fd_write = (fd, iovs, n, written) => {
  let total = 0, text = "";
  for (let i = 0; i < n; i++) {
    const ptr = view().getUint32(iovs + i * 8, true), len = view().getUint32(iovs + i * 8 + 4, true);
    text += new TextDecoder().decode(new Uint8Array(memory.buffer, ptr, len));
    total += len;
  }
  console.log(`wasm fd${fd}: ${text}`);
  view().setUint32(written, total, true);
  return 0;
};
export const fd_close = () => BADF;
export const fd_seek = () => BADF;
export const fd_fdstat_get = () => BADF;
export const proc_exit = (code) => { throw new Error(`proc_exit ${code}`); };
