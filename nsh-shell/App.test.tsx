// `nsh test`: the app headless against the real crate, as a Windows
// desktop window. No network: search and playback need YouTube and are
// checked by the Windows run in CI (.github/workflows/nsh-shell.yml).
import { expect, open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1100, height: 720 } as const;

test("starts on the search page", async () => {
  const app = await open("./App.tsx", desktop);
  expect(app.texts()).toContain("Search for a video");
  expect(app.shows("label:Search YouTube")).toBe(true);
});

test("the gallery shows every component and Escape leaves it", async () => {
  const app = await open("./App.tsx", desktop);
  await app.keyboard.press("ctrl+shift+g");
  for (const title of ["Buttons", "Search field", "Seek bar", "Spinner", "Video row", "Notice"]) {
    expect(app.texts()).toContain(title);
  }
  await app.keyboard.press("escape");
  expect(app.texts()).toContain("Search for a video");
});

test("a skin recolours the window in place", async () => {
  const app = await open("./App.tsx", desktop);
  await app.type("label:Search YouTube", "kept");
  const before = app.viewStyle("id:search-box")?.backgroundColor;
  await app.press("role:combobox[Skin]");
  await app.waitFor("role:option[Night Voyage]");
  await app.press("role:option[Night Voyage]");
  expect(before).toBeDefined();
  expect(app.value("label:Search YouTube")).toBe("kept");
  expect(app.viewStyle("id:search-box")?.backgroundColor).not.toBe(before);
});

test("the clear button empties the search box", async () => {
  const app = await open("./App.tsx", desktop);
  await app.type("label:Search YouTube", "music");
  await app.press("label:Clear the search");
  expect(app.value("label:Search YouTube")).toBe("");
  expect(app.shows("label:Clear the search")).toBe(false);
});

test("controls are big enough to press and named", async () => {
  const app = await open("./App.tsx", desktop);
  await app.keyboard.press("ctrl+shift+g");
  for (const label of ["Play", "Pause", "Close"]) {
    const box = app.layout(`label:${label}`);
    expect(box).not.toBeNull();
    expect((box?.height ?? 0) >= 28).toBe(true);
  }
});
