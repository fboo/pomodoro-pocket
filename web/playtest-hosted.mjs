// The timer as the gizlet.io player runs it: the page in a frame sandboxed
// without allow-same-origin, on another origin than the host page, which reads
// the keys through gizlet-input and keeps the app's saves. Run after
// ./scripts/dev.sh web.
import { chromium } from "playwright";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";

// gizlet-input, which the page loads from /sdk/input/ on its own host: gizlet/device-input's web/src
// (./scripts/dev.sh test-web passes the copy Cargo.lock pins).
const sdk = process.env.GIZLET_INPUT_SDK;
if (!sdk) throw Error("Set GIZLET_INPUT_SDK to gizlet/device-input's web/src, or run ./scripts/dev.sh test-web");

const KEY = "io.github.fboo.pomodoro-pocket.save.v2";
const HOST = `<!doctype html><meta charset="utf-8"><title>player</title>
<style>html,body{margin:0;height:100%;background:#000}iframe{width:100%;height:100%;border:0;display:block}</style>
<script type="importmap">{ "imports": { "gizlet-input": "/sdk/input/1.js" } }</script>
<iframe id="game" sandbox="allow-scripts" tabindex="-1"></iframe>
<script type="module">
  import { connectFrame } from "gizlet-input";
  const iframe = document.getElementById("game");
  window.saved = {};
  window.host = connectFrame(iframe, { storage: { load: () => window.saved, save: (k, v) => { if (v === null) delete window.saved[k]; else window.saved[k] = v; } } });
  iframe.src = new URL("/pomodoro/", location.href.replace("127.0.0.1", "localhost")).href;
</script>`;

const types = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".wasm": "application/wasm" };
const server = createServer(async (request, response) => {
  const path = new URL(request.url, "http://localhost").pathname;
  const sdkFile = /^\/sdk\/input\/(?:\d+\.\d+\.\d+\/)?([\w.-]+\.js)$/.exec(path)?.[1];
  if (sdkFile) {
    try {
      const body = await readFile(join(sdk, sdkFile === "1.js" ? "index.js" : sdkFile));
      response.writeHead(200, { "Content-Type": "text/javascript", "Access-Control-Allow-Origin": "*" });
      return response.end(body);
    } catch {
      return response.writeHead(404).end();
    }
  }
  if (path === "/host.html") {
    response.writeHead(200, { "Content-Type": "text/html" });
    return response.end(HOST);
  }
  const name = path === "/pomodoro/" ? "index.html" : /^\/pomodoro\/([\w.-]+)$/.exec(path)?.[1];
  try {
    if (!name || !types[extname(name)]) throw Error();
    let bytes = await readFile(new URL(`../dist/web/${name}`, import.meta.url));
    // As a web package has it, whatever the build was for: gizlet-input from /sdk/ on the same host.
    if (name === "index.html") bytes = Buffer.from(bytes.toString().replace(/"gizlet-input": "[^"]*"/, '"gizlet-input": "/sdk/input/1.js"'));
    // As gizlet.io serves them under /play/...: a sandbox CSP allowing this host.
    const headers = { "Content-Type": types[extname(name)], "Access-Control-Allow-Origin": "*" };
    const self = `http://${request.headers.host}`;
    if (name.endsWith(".html")) headers["Content-Security-Policy"] = `sandbox allow-scripts allow-pointer-lock; default-src ${self} data: blob:; script-src ${self} blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src ${self} 'unsafe-inline'; base-uri 'none'; form-action 'none'`;
    response.writeHead(200, headers);
    response.end(bytes);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const port = server.address().port;
const browser = await chromium.launch({ args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
try {
  const page = await browser.newPage({ viewport: { width: 1024, height: 768 } });
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(`http://127.0.0.1:${port}/host.html`);
  const game = page.frameLocator("#game");
  const screen = name => game.locator(`canvas[data-screen="${name}"]`).waitFor({ timeout: 120_000 });
  const press = async key => {
    await page.keyboard.down(key);
    await page.waitForTimeout(300);
    await page.keyboard.up(key);
    await page.waitForTimeout(500);
  };
  const focusMinutes = () => page.evaluate(key => window.saved[key]?.match(/^focus (\d+)$/m)?.[1], KEY);
  // The keys the player's mapping gives each button, as gizlet-input reports
  // them; the browser keeps Escape, Tab and Backspace, so those never reach the app.
  const keyOf = button => page.evaluate(
    name => window.host.keysFor(name).find(key => !["Escape", "Tab", "Backspace"].includes(key)),
    button,
  );

  await screen("timer");
  // The host page keeps the focus; the frame only gets the state.
  await page.evaluate(() => { document.activeElement?.blur(); window.focus(); });
  if (await game.locator("html.hosted").count() !== 1) throw Error("The page did not see the player");
  if (await game.locator(".grip").first().isVisible()) throw Error("The case's buttons show inside the player");
  await press(await keyOf("y"));
  await screen("settings");
  await press(await keyOf("right"));
  const first = await focusMinutes();
  if (!first) throw Error("The settings change was not saved by the host");
  // Reloading the frame restores the save from the host.
  const reloaded = page.waitForEvent("framenavigated", frame => frame !== page.mainFrame());
  await page.evaluate(() => { const frame = document.getElementById("game"); frame.src = frame.src; });
  await reloaded;
  await screen("timer");
  await page.waitForTimeout(500);
  await press(await keyOf("y"));
  await screen("settings");
  await press(await keyOf("right"));
  if (await focusMinutes() !== String(Number(first) + 5)) throw Error("The save was not restored from the host's storage");
  // Escape and Tab belong to the browser: they do not act as B or Select.
  await press("Escape");
  await press("Tab");
  await page.waitForTimeout(500);
  if (await game.locator('canvas[data-screen="settings"]').count() !== 1) throw Error("Escape or Tab acted in the app");
  await press(await keyOf("b"));
  await screen("timer");
  // The on-screen buttons of the player's case.
  await page.evaluate(() => window.host.press("touch", "y"));
  await page.waitForTimeout(200);
  await page.evaluate(() => window.host.release("touch"));
  await screen("settings");
  await page.evaluate(() => window.host.press("touch", "right"));
  await page.waitForTimeout(200);
  await page.evaluate(() => window.host.release("touch"));
  await page.waitForTimeout(600);
  if (await focusMinutes() === String(Number(first))) throw Error("The player's D-pad did not reach the app");
  if (errors.length) throw Error(`Page errors: ${errors.join("; ")}`);
  console.log("The timer runs inside the sandboxed player frame and keeps its save with the host");
} finally {
  await browser.close();
  server.close();
}
