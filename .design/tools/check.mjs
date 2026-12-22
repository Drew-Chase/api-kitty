// Checks the mockups in a headless browser: script errors, clipped controls at two window sizes in every font,
// colors that bypass tokens.json, and every docking operation.
// Usage: node .design/tools/check.mjs
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { screens } from "./screens.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const browser = [process.env.BROWSER_PATH, "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Google/Chrome/Application/chrome.exe"].find((p) => p && existsSync(p));
if (!browser) throw new Error("No Edge or Chrome found. Set BROWSER_PATH.");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let failed = 0;
const report = (ok, name, detail = "") => { if (!ok) failed++; console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? ": " + detail : ""}`); };

for (const f of ["kit.css", "kit.js", "dock.js", "panels.js", "screens.js"]) {
  const raw = readFileSync(join(root, "mockups", f), "utf8").match(/#[0-9a-f]{6}\b|#[0-9a-f]{3}\b(?=[;"' ])|rgba?\(/gi) ?? [];
  report(!raw.length, `${f} uses only token colors`, raw.join(" "));
}

const profile = mkdtempSync(join(tmpdir(), "kitten-check-"));
const child = spawn(browser, ["--headless=new", "--disable-gpu", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank"], { stdio: "ignore" });
const giveUp = setTimeout(() => { console.log("FAIL timed out"); child.kill(); process.exit(1); }, 55000);
try {
  const portFile = join(profile, "DevToolsActivePort");
  while (!existsSync(portFile) || !readFileSync(portFile, "utf8").includes("\n")) await sleep(100);
  const port = readFileSync(portFile, "utf8").split("\n")[0].trim();
  const page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let id = 0, errors = [], loaded = () => {};
  const waiting = new Map();
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) waiting.get(m.id)(m);
    if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    if (m.method === "Page.loadEventFired") loaded();
  };
  const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  const evaluate = async (expression) => {
    const { result } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? "evaluate failed");
    return result.result.value;
  };
  const open = async (file, args = "") => {
    const done = new Promise((r) => (loaded = r));
    await send("Page.navigate", { url: pathToFileURL(join(root, "mockups", `${file}.html`)) + args });
    await done;
    await evaluate("document.fonts.ready.then(() => new Promise((r) => setTimeout(r, 60)))");
  };
  await send("Runtime.enable"); await send("Page.enable");

  for (const font of ["pixel", "mono", "system"]) for (const [width, height] of [[1440, 900], [1024, 700]]) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    for (const s of screens.filter((s) => !s.font)) {
      errors = [];
      await open(s.file, "?static&font=" + font);
      const clipped = await evaluate(`$$(".btn,.tab,.tools,.subtabs,.tablist,.title,.status,.chip,.select,.dialog,.prop,.grid").filter((e) => e.checkVisibility() && e.scrollWidth > e.clientWidth + 1)
        .map((e) => e.className + " '" + e.innerText.slice(0, 30).replace(/\\s+/g, " ") + "' by " + (e.scrollWidth - e.clientWidth)).join("; ")`);
      report(!errors.length && !clipped, `${s.id} at ${width}x${height}, ${font} font`, [...errors, clipped].filter(Boolean).join("; "));
    }
  }

  await open("09b-settings");
  report(await evaluate(`$('[data-set-font="mono"]').click(); getComputedStyle($(".menu")).fontFamily.startsWith('"JetBrains Mono"')`), "font setting applies at once");
  await open("03-endpoint-editor");
  report(await evaluate(`document.documentElement.dataset.font === "mono"`), "font setting is remembered");
  await evaluate(`localStorage.removeItem("kitten.font")`);

  await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
  await open("02-workspace");
  await evaluate("dock.reset()");
  await evaluate(`
    window.shape = (n = dock.root) => n.kids ? n.dir + "(" + n.kids.map(shape).join(" ") + ")" : "[" + n.tabs.join(",") + "]";
    window.rect = (id) => $$(".group").find((g) => g.node.tabs.includes(id)).getBoundingClientRect();
    window.drag = (id, x, y, escape) => {
      const fire = (type, on, cx, cy) => on.dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: cx, clientY: cy, button: 0 }));
      const tab = $('[data-panel="' + id + '"]'), r = tab.getBoundingClientRect();
      fire("pointerdown", tab, r.x + 9, r.y + 9); fire("pointermove", window, x, y);
      if (escape) dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" })); else fire("pointerup", window, x, y);
      return shape();
    }; 0`);
  const same = async (name, code, want) => { const got = await evaluate(code); report(got === want, name, got === want ? "" : `got ${got}, wanted ${want}`); };
  const start = await evaluate("shape()");
  await same("Escape cancels a drag", `{ const r = rect("book"); drag("docs", r.x + r.width / 2, r.bottom - 20, true) }`, start);
  await same("split below", `{ const r = rect("book"); drag("docs", r.x + r.width / 2, r.bottom - 20) }`, "h([explorer] v(h(v([book,cat] [docs]) [response]) [history,problems]))");
  await open("02-workspace");
  await same("layout survives a reload", `JSON.parse(localStorage.getItem("kitten.layout.workspace")).kids.length + " " + dock.groups().map((g) => g.tabs.join()).join("|")`, "2 explorer|book,cat|docs|response|history,problems");
  await evaluate(`window.shape = (n = dock.root) => n.kids ? n.dir + "(" + n.kids.map(shape).join(" ") + ")" : "[" + n.tabs.join(",") + "]";
    window.rect = (id) => $$(".group").find((g) => g.node.tabs.includes(id)).getBoundingClientRect();
    window.drag = (id, x, y) => { const fire = (type, on, cx, cy) => on.dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: cx, clientY: cy, button: 0 }));
      const tab = $('[data-panel="' + id + '"]'), r = tab.getBoundingClientRect(); fire("pointerdown", tab, r.x + 9, r.y + 9); fire("pointermove", window, x, y); fire("pointerup", window, x, y); return shape(); }; 0`);
  await same("group as a tab", `{ const r = rect("response"); drag("docs", r.x + r.width / 2, r.y + r.height / 2) }`, start.replace("[response,docs]", "[response,docs]"));
  await same("reorder tabs", `{ const r = $('[data-panel="response"]').getBoundingClientRect(); drag("docs", r.x + 3, r.y + 10) }`, start.replace("[response,docs]", "[docs,response]"));
  await same("dock to the window edge", `{ const r = $(".dock").getBoundingClientRect(); drag("history", r.right - 3, r.y + 300) }`, "h([explorer] v(h([book,cat] [docs,response]) [problems]) [history])");
  await same("resize with the keyboard", `{ const a = rect("explorer").width; for (let i = 0; i < 4; i++) $(".bar").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight" })); Math.round(rect("explorer").width - a) }`, 64);
  await same("typed text survives a move", `{ $(".url input").value = "/typed"; const r = rect("problems"); drag("book", r.x + 100, r.y + r.height / 2); $$(".url input").some((i) => i.value === "/typed") }`, true);
  await same("zoom shows one group", `dock.zoom(dock.groups()[0]); const n = $$(".group").length; dock.zoom(dock.groups()[0]); n`, 1);
  await same("reset restores the start", `dock.reset(); shape()`, start);
  await same("sending, then the result", `(async () => { $("[data-send]").click(); const a = $("[data-response] h2").innerText; await new Promise((r) => setTimeout(r, 1600)); return a + " > " + $("[data-response] b").innerText; })()`, "Chasing a response > 201 Created");
  report(!errors.length, "no script errors while docking", errors.join("; "));
  await send("Browser.close");
  ws.close();
} finally {
  clearTimeout(giveUp);
  child.kill();
  await sleep(500);
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
}
console.log(failed ? `${failed} failed` : "All checks passed");
process.exitCode = failed ? 1 : 0;
