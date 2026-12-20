// The page's side of the app: the browser has no folder of its own, so the save
// file lives in the storage gizlet-input hands the page — the gizlet.io player
// keeps it for the sandboxed app, and on a page of its own the same calls use
// localStorage. The canvas is named after the screen, which the browser tests
// wait for.
addToLibrary({
  pomodoro_restore_save__deps: ["$FS"],
  pomodoro_restore_save() {
    try {
      const kept = globalThis.gizletInput.storage.getItem("io.github.fboo.pomodoro-pocket.save.v2");
      if (kept !== null) {
        FS.mkdirTree("/save");
        FS.writeFile("/save/pomodoro-pocket.save", kept);
      }
    } catch (error) {
      console.warn("Could not restore the save", error.message);
    }
  },
  pomodoro_flush_save__deps: ["$FS"],
  pomodoro_flush_save() {
    try {
      const text = FS.readFile("/save/pomodoro-pocket.save", { encoding: "utf8" });
      globalThis.gizletInput.storage.setItem("io.github.fboo.pomodoro-pocket.save.v2", text);
      return 1;
    } catch (error) {
      console.warn("Could not keep the save", error.message);
      return 0;
    }
  },
  pomodoro_chinese() {
    const asked = new URLSearchParams(globalThis.location?.search ?? "").get("lang");
    const tag = asked || globalThis.navigator?.language || "en";
    return tag.toLowerCase().startsWith("zh") ? 1 : 0;
  },
  pomodoro_screen(name) {
    const canvas = document.querySelector("#canvas");
    if (!canvas) return;
    canvas.dataset.screen = UTF8ToString(name);
    const status = document.querySelector("#status");
    if (status) status.hidden = true;
  },
});
