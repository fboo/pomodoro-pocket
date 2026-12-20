// The emscripten module's host object: the canvas, and what to say when the wasm
// module cannot start. The app names the canvas after its screen through
// saves.js, and hides the loading line once it draws.
const canvas = document.querySelector("canvas");
const statusText = document.querySelector("#status");
var Module = {
  canvas,
  onAbort(reason) {
    statusText.hidden = false;
    statusText.textContent = `计时器没能启动：${reason}`;
  },
};
