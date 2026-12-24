// Opens a web game in a browser without a window and does what it is told; for tests by hand.
//
//   node browse.mjs <folder> <chrome|firefox> <folder for pictures> <step>...
//
// Steps: `shot name`, `key Enter`, `click x y`, `tap x y`, `wait ms`, `reload`, `eval code`,
// `size width height`, `times n step,step`. What is in BEFORE runs before the page does, and
// SCALE is how many pixels a point has. The log of the page is printed; it fails when the game does.
import { spawn } from "node:child_process";
import { createReadStream, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";

const [folder, browser, pictures, ...steps] = process.argv.slice(2);
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const sleep = (time) => new Promise((done) => setTimeout(done, time));

const server = createServer((ask, answer) => {
  const path = normalize(new URL(ask.url, "http://x").pathname);
  const file = join(folder, path.endsWith("/") ? path + "index.html" : path);
  try {
    const size = statSync(file).size;
    const type = TYPES[extname(file)] ?? "application/octet-stream";
    answer.writeHead(200, { "Content-Type": type, "Content-Length": size });
    createReadStream(file).pipe(answer);
  } catch {
    answer.writeHead(404).end();
  }
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const page = `http://127.0.0.1:${server.address().port}/`;

const SCALE = process.env.SCALE ?? "1";
const profile = mkdtempSync(join(tmpdir(), "rowl-web-"));
const chrome = browser === "chrome";
const program = chrome ? "google-chrome" : "firefox";
const options = chrome
  ? ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run",
     "--mute-audio", "--enable-unsafe-swiftshader", "--window-size=1280,720",
     `--force-device-scale-factor=${SCALE}`, "about:blank"]
  : ["--headless", "--remote-debugging-port", "0", "--profile", profile, "--no-remote", "about:blank"];
if (!chrome) writeFileSync(join(profile, "user.js"), `user_pref("layout.css.devPixelsPerPx", "${SCALE}");\n`);
const child = spawn(program, options, { stdio: ["ignore", "ignore", "pipe"], detached: true });
const address = await new Promise((done, failed) => {
  let text = "";
  child.stderr.on("data", (data) => {
    text += data;
    const found = text.match(/listening on (ws:\S+)/);
    if (found) done(found[1]);
  });
  child.on("exit", () => failed(new Error(text)));
  setTimeout(() => failed(new Error(`${program} does not start: ${text}`)), 30_000).unref();
});

const socket = new WebSocket(chrome ? address : `${address}/session`);
await new Promise((done, failed) => ((socket.onopen = done), (socket.onerror = failed)));
let number = 0;
let session;
const waiting = new Map();
const send = (method, params = {}) =>
  new Promise((done, failed) => {
    waiting.set(++number, { done, failed });
    socket.send(JSON.stringify({ id: number, method, params, ...(session && { sessionId: session }) }));
  });
let broken = false;
const tell = (text) => {
  console.log(`  | ${text}`);
  if (/unreachable|RuntimeError|panicked/.test(text)) broken = true;
};
socket.onmessage = ({ data }) => {
  const { id, method, params, result, error, message } = JSON.parse(data);
  if (id) {
    const { done, failed } = waiting.get(id);
    return error ? failed(new Error(message ?? JSON.stringify(error))) : done(result);
  }
  if (method === "Runtime.consoleAPICalled") tell(params.args.map((one) => one.value ?? one.description).join(" "));
  if (method === "Runtime.exceptionThrown") tell(params.exceptionDetails.exception?.description);
  if (method === "log.entryAdded") tell(params.text);
};

let context;
const keys = { Enter: "\uE007", Escape: "\uE00C", " ": " ", ArrowDown: "\uE015", ArrowUp: "\uE013", F5: "\uE035" };
const run = chrome
  ? {
      async open() {
        const { targetId } = await send("Target.createTarget", { url: "about:blank" });
        ({ sessionId: session } = await send("Target.attachToTarget", { targetId, flatten: true }));
        await Promise.all([send("Runtime.enable"), send("Page.enable")]);
      },
      before: (code) => send("Page.addScriptToEvaluateOnNewDocument", { source: code }),
      go: (url) => send("Page.navigate", { url }),
      async eval(code) {
        const { result } = await send("Runtime.evaluate", { expression: code, awaitPromise: true, returnByValue: true });
        return result.value ?? result.description;
      },
      shot: async () => (await send("Page.captureScreenshot", { format: "png" })).data,
      async key(key) {
        const code = key === " " ? "Space" : /^\d$/.test(key) ? `Digit${key}` : key.length === 1 ? `Key${key.toUpperCase()}` : key;
        const number = { Enter: 13, Escape: 27, " ": 32, ArrowUp: 38, ArrowDown: 40 }[key] ?? key.toUpperCase().charCodeAt(0);
        const about = { key, code, windowsVirtualKeyCode: number };
        await send("Input.dispatchKeyEvent", { type: "keyDown", ...about, ...(key.length === 1 && { text: key }) });
        await send("Input.dispatchKeyEvent", { type: "keyUp", ...about });
      },
      async click(x, y) {
        const mouse = (type, buttons) =>
          send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons, clickCount: 1 });
        await mouse("mouseMoved", 0);
        await mouse("mousePressed", 1);
        await mouse("mouseReleased", 0);
      },
      async tap(x, y) {
        await send("Emulation.setTouchEmulationEnabled", { enabled: true });
        await send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
        await send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      },
      size: (width, height) =>
        send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }),
      end: () => ((session = undefined), send("Browser.close")),
    }
  : {
      async open() {
        await send("session.new", { capabilities: {} });
        await send("session.subscribe", { events: ["log.entryAdded"] });
        const { contexts } = await send("browsingContext.getTree");
        context = contexts[0].context;
      },
      before: (code) => send("script.addPreloadScript", { functionDeclaration: `() => {${code}}` }),
      go: (url) => send("browsingContext.navigate", { context, url, wait: "complete" }),
      async eval(code) {
        const answer = await send("script.evaluate", { expression: code, target: { context }, awaitPromise: true });
        return answer.result?.value ?? answer.exceptionDetails?.text;
      },
      shot: async () => (await send("browsingContext.captureScreenshot", { context })).data,
      act: (type, actions, parameters) =>
        send("input.performActions", { context, actions: [{ type, id: `${type}-${parameters?.pointerType}`, actions, ...(parameters && { parameters }) }] }),
      key: (key) =>
        run.act("key", [{ type: "keyDown", value: keys[key] ?? key }, { type: "keyUp", value: keys[key] ?? key }]),
      point: (x, y, pointerType) =>
        run.act("pointer", [{ type: "pointerMove", x, y }, { type: "pointerDown", button: 0 }, { type: "pause", duration: 30 }, { type: "pointerUp", button: 0 }], { pointerType }),
      click: (x, y) => run.point(x, y, "mouse"),
      tap: (x, y) => run.point(x, y, "touch"),
      size: (width, height) => send("browsingContext.setViewport", { context, viewport: { width, height } }),
      end: () => send("browser.close"),
    };

const ready = async () => {
  const start = Date.now();
  for (;;) {
    const state = await run.eval(
      `(() => { const cover = document.getElementById("cover"), text = document.getElementById("text");
        return !cover ? "none" : cover.hidden ? "plays" : text.hidden ? "loads" : text.textContent; })()`,
    );
    if (state === "plays") return console.log(`plays after ${Date.now() - start} ms`);
    if (!["loads", "none"].includes(state) || Date.now() - start > 60_000) throw new Error(`the page says: ${state}`);
    await sleep(50);
  }
};
let failed = false;
try {
  await run.open();
  if (SCALE === "1") await run.size(1280, 720);
  if (process.env.BEFORE) await run.before(process.env.BEFORE);
  await run.go(page);
  await ready();
  const act = async (step) => {
    const [what, ...rest] = step.split(" ");
    if (what === "times") {
      for (let i = 0; i < Number(rest[0]); i++) for (const one of rest.slice(1).join(" ").split(",")) await act(one);
    } else if (what === "wait") await sleep(Number(rest[0]));
    else if (what === "shot") writeFileSync(join(pictures, `${rest[0]}.png`), Buffer.from(await run.shot(), "base64"));
    else if (what === "eval") console.log(await run.eval(rest.join(" ")));
    else if (what === "reload") await run.go(page), await ready();
    else if (what === "key") await run.key(rest[0] === "Space" ? " " : rest[0]);
    else await run[what](...rest.map(Number));
  };
  for (const step of steps) await act(step);
} catch (error) {
  console.error(String(error));
  failed = true;
  writeFileSync(join(pictures, "failed.png"), Buffer.from(await run.shot().catch(() => ""), "base64"));
}
await Promise.race([run.end().catch(() => {}), sleep(3000)]);
await Promise.race([new Promise((done) => child.on("exit", done)), sleep(3000)]);
try {
  process.kill(-child.pid);
} catch {
  // It is gone.
}
await sleep(200);
rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
process.exit(failed || broken ? 1 : 0);
