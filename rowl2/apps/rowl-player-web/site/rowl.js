// Loads the game and keeps its saves.
import init, { Game } from "./player.js";
import { useMemory } from "./wasi.js";

const say = window.rowlSay;
const bar = document.getElementById("bar");

// Keys that belong to the browser: reloading, its tools, and everything together with Ctrl.
window.addEventListener(
  "keydown",
  (key) => {
    const together = (key.ctrlKey && key.key !== "Control") || key.metaKey;
    if (key.key === "F5" || key.key === "F12" || together) {
      key.stopImmediatePropagation();
    }
  },
  { capture: true },
);

/** Loads the package, whose parts are only there because some servers refuse large files. */
async function load({ size, parts }) {
  // A phone has no room for it twice.
  const whole = new Uint8Array(size);
  let done = 0;
  for (const part of parts) {
    const answer = await fetch(part);
    if (!answer.ok) throw new Error(`${part}: ${answer.status}`);
    const reader = answer.body.getReader();
    for (;;) {
      const { done: end, value } = await reader.read();
      if (end) break;
      if (done + value.length > size) throw new Error(`more than ${size} bytes`);
      whole.set(value, done);
      done += value.length;
      bar.value = done / size;
    }
  }
  if (done !== size) throw new Error(`${done} bytes instead of ${size}`);
  return whole;
}

const answer = (ask) =>
  new Promise((done, failed) => {
    ask.onsuccess = () => done(ask.result);
    ask.onerror = () => failed(ask.error);
  });

// While the page is left, only this place keeps something at once. It is small, so everything moves
// out of it at the next start.
let leaving = false;
const late = (id) => `rowl-${id}/`;
// The first letter tells an empty file from one that was removed.
const to_text = (data) => (data ? "d" : "x") + btoa(Array.from(data ?? [], (byte) => String.fromCharCode(byte)).join(""));
const to_data = (text) => Uint8Array.from(atob(text.slice(1)), (letter) => letter.charCodeAt(0));

/** The files of the last times, and what keeps new ones. Without a place for them it still plays. */
async function open(id) {
  try {
    const ask = indexedDB.open(`rowl-${id}`, 1);
    ask.onupgradeneeded = () => ask.result.createObjectStore("files");
    const base = await answer(ask);
    // Another tab with a newer page is not held up.
    base.onversionchange = () => base.close();
    const store = (mode) => base.transaction("files", mode).objectStore("files");
    // Something is only sure to stay when all of the transaction is done.
    const change = (path, data) =>
      new Promise((done, failed) => {
        const files = store("readwrite");
        files.transaction.oncomplete = done;
        files.transaction.onabort = () => failed(files.transaction.error);
        if (data) files.put(data, path);
        else files.delete(path);
      });
    const last = Object.keys(localStorage).filter((name) => name.startsWith(late(id)));
    for (const name of last) {
      const [text, path] = [localStorage.getItem(name), name.slice(late(id).length)];
      try {
        await change(path, text.startsWith("d") ? to_data(text) : undefined);
        localStorage.removeItem(name);
      } catch (error) {
        console.error(`${path} stays where it is`, error);
      }
    }
    const files = store("readonly");
    const [names, data] = await Promise.all([answer(files.getAllKeys()), answer(files.getAll())]);
    // Otherwise the browser may throw saves away when it runs out of space.
    navigator.storage?.persist?.().catch(() => {});
    const keep = (path, data) => {
      try {
        if (leaving) localStorage.setItem(late(id) + path, to_text(data));
      } catch (error) {
        console.warn(`${path} may come too late`, error);
      }
      change(path, data).catch((error) => console.error(`${path} is not kept`, error));
    };
    return [names.map((name, at) => [name, data[at]]), keep];
  } catch (error) {
    console.warn("nothing is kept", error);
    return [[], () => {}];
  }
}

/** After the graphics card was lost the page starts anew, but not again and again. */
function restart() {
  const last = Number(sessionStorage.getItem("rowl-restart"));
  sessionStorage.setItem("rowl-restart", String(Date.now()));
  if (Date.now() - last > 30_000) location.reload();
  else say("broke", "retry");
}

let broken = false;
const broke = (error) => {
  if (broken) return;
  broken = true;
  console.error(error);
  say("broke", "retry");
};

async function start() {
  const about = JSON.parse(document.getElementById("game").textContent);
  // Only the game has the package after this.
  const game = await Promise.all([load(about), init()]).then(([data]) => new Game(data));
  document.title = game.name || document.title;
  const [files, keep] = await open(game.id);
  const over = (again) => (again ? restart() : say("over", "again"));
  const running = game.play([...navigator.languages], files, keep, over);
  document.getElementById("cover").hidden = true;
  document.addEventListener("visibilitychange", () => running.seen(!document.hidden));
  window.addEventListener("pagehide", () => {
    leaving = true;
    running.seen(false);
  });
  // The game ended when the page was left; there is nothing to come back to.
  window.addEventListener("pageshow", (event) => event.persisted && location.reload());
}

window.addEventListener("error", (event) => {
  if (event.error instanceof WebAssembly.RuntimeError) broke(event.error);
});
window.addEventListener("unhandledrejection", (event) => {
  if (event.reason instanceof WebAssembly.RuntimeError) broke(event.reason);
});
globalThis.__rowlMemory = useMemory;
start().catch((error) => {
  console.error(error);
  if (!broken) say("load", "retry");
});
