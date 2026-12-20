// The timer on a page of its own, as the Store's Play online opens it: the case
// beside the screen, the keyboard through gizlet-input, and the save kept in the
// page's own storage. Run after ./scripts/dev.sh web.
import { chromium } from "playwright";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";

// gizlet-input, which the page loads from /sdk/input/ on its own host: gizlet/device-input's web/src
// (./scripts/dev.sh test-web passes the copy Cargo.lock pins).
const sdk = process.env.GIZLET_INPUT_SDK;
if (!sdk) throw Error("Set GIZLET_INPUT_SDK to gizlet/device-input's web/src, or run ./scripts/dev.sh test-web");

const KEY = "io.github.fboo.pomodoro-pocket.save.v2";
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
  const name = path === "/pomodoro/" ? "index.html" : /^\/pomodoro\/([\w.-]+)$/.exec(path)?.[1];
  try {
    if (!name || !types[extname(name)]) throw Error();
    const bytes = await readFile(new URL(`../dist/web/${name}`, import.meta.url));
    response.writeHead(200, { "Content-Type": types[extname(name)], "Access-Control-Allow-Origin": "*" });
    response.end(bytes);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const browser = await chromium.launch({ args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
try {
  const page = await browser.newPage({ viewport: { width: 560, height: 796 }, hasTouch: true, deviceScaleFactor: 2 });
  await page.addInitScript(() => window.addEventListener("gizlet:resize", event => { window.lastScreenResize = event.detail; }));
  page.on("pageerror", error => console.error(error.message));
  page.on("console", message => { if (["error", "warning"].includes(message.type())) console.error(message.text()); });
  await page.goto(`http://127.0.0.1:${server.address().port}/pomodoro/`);
  const screen = name => page.locator(`canvas[data-screen="${name}"]`).waitFor({ timeout: 120_000 });
  const press = async key => {
    await page.keyboard.down(key);
    await page.waitForTimeout(300);
    await page.keyboard.up(key);
    await page.waitForTimeout(500);
  };
  const focusMinutes = () => page.evaluate(key => Number(localStorage.getItem(key)?.match(/^focus (\d+)$/m)?.[1] ?? 0), KEY);
  // The keys the player's mapping gives each button, as gizlet-input reports
  // them; the browser keeps Escape, Tab and Backspace, so those never reach the app.
  const keyOf = button => page.evaluate(
    name => globalThis.gizletInput.keysFor(name).find(key => !["Escape", "Tab", "Backspace"].includes(key)),
    button,
  );

  await screen("timer");
  // The page opens the audio at the start, so a chime 25 minutes later still
  // finds a device; the first touch lets the browser start it.
  const opened = await page.evaluate(() => (window.miniaudio?.devices ?? []).filter(Boolean).length);
  if (opened < 1) throw Error("The page opened no audio device");
  await page.locator("canvas").click();
  await page.waitForTimeout(800);
  const audio = await page.evaluate(() => (window.miniaudio?.devices ?? []).filter(Boolean).map(device => device.webaudio?.state));
  if (!audio.includes("running")) throw Error(`The audio did not start: ${JSON.stringify(audio)}`);
  // Y opens the settings; the D-pad's right steps the focus length by five.
  await press(await keyOf("y"));
  await screen("settings");
  await press(await keyOf("right"));
  const first = await focusMinutes();
  if (!first) throw Error("The settings change was not saved");
  // The on-screen case's buttons press Gizlet buttons too.
  const right = await page.locator('[data-button="right"]').boundingBox();
  await page.touchscreen.tap(right.x + right.width / 2, right.y + right.height / 2);
  await page.waitForTimeout(600);
  if (await focusMinutes() === first) throw Error("The case's D-pad did not step the value");
  // B goes back to the timer.
  await press(await keyOf("b"));
  await screen("timer");
  // Key labels: every case button names its keys.
  const toggle = page.locator("#key-labels");
  await toggle.click();
  await page.locator('[data-button="a"] kbd').waitFor({ state: "visible" });
  if (await page.locator("[data-button] kbd:visible").count() !== 12) throw Error("Missing button labels");
  await toggle.press("Enter");
  await page.locator('[data-button="a"] kbd').waitFor({ state: "hidden" });
  // The save survives a reload, and the app starts from it.
  const kept = await focusMinutes();
  await page.reload();
  await screen("timer");
  await page.locator("canvas").click();
  await press(await keyOf("y"));
  await screen("settings");
  await press(await keyOf("right"));
  if (await focusMinutes() !== kept + 5) throw Error("The save was not restored after a reload");
  // Every shape fits: the case inside the window, the display inside the case.
  for (const [width, height] of [[560, 796], [1200, 500], [760, 980], [390, 720]]) {
    await page.setViewportSize({ width, height });
    await page.waitForFunction(() => {
      const canvas = document.querySelector("canvas");
      const rect = canvas.getBoundingClientRect();
      const display = document.querySelector(".screen").getBoundingClientRect();
      const machine = document.querySelector(".handheld").getBoundingClientRect();
      const viewport = window.gizletViewport;
      const scale = Math.min(innerWidth / 560, innerHeight / 796);
      const near = (actual, expected) => Math.abs(actual - expected) < 1;
      const controlsBelow = [...document.querySelectorAll("button")].every(button => {
        const control = button.getBoundingClientRect();
        return control.top >= display.bottom && control.bottom <= machine.bottom
          && control.left >= machine.left && control.right <= machine.right;
      });
      return machine.height > machine.width && near(machine.width, 560 * scale) && near(machine.height, 796 * scale)
        && near(machine.left, (innerWidth - machine.width) / 2) && near(machine.top, (innerHeight - machine.height) / 2)
        && Math.abs(display.width / display.height - 4 / 3) < 0.002 && controlsBelow
        && ["left", "top", "width", "height"].every(edge => near(rect[edge], display[edge]))
        && viewport && window.lastScreenResize === viewport && viewport.width === rect.width && viewport.height === rect.height
        && viewport.aspectRatio === rect.width / rect.height && viewport.pixelRatio === devicePixelRatio
        && viewport.pixelWidth === Math.round(rect.width * devicePixelRatio) && viewport.pixelHeight === Math.round(rect.height * devicePixelRatio)
        && canvas.width === viewport.pixelWidth && canvas.height === viewport.pixelHeight;
    }, null, { timeout: 15_000 });
  }
  console.log("The timer runs on its own page, keeps its save and fits every window");
} finally {
  await browser.close();
  server.close();
}
