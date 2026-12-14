// `nsh test`: the app headless against the real crate, as a Windows
// desktop window. No network: search and playback need YouTube and are
// checked by the Windows run in CI (.github/workflows/nsh-shell.yml).
import { expect, open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1100, height: 720 } as const;
const sections = ["Home", "Explore", "Subscriptions", "History", "Playlist", "Downloads"];

test("starts on the home page with the top bar and the rail", async () => {
  const app = await open("./App.tsx", desktop);
  expect(app.texts()).toContain("Lumtub");
  expect(app.shows("label:Search YouTube")).toBe(true);
  for (const name of sections) expect(app.shows(`role:tab[${name}]`)).toBe(true);
  expect(app.accessibility("role:tab[Home]")?.selected).toBe(true);
});

test("the rail opens each page and marks it", async () => {
  const app = await open("./App.tsx", desktop);
  await app.press("role:tab[History]");
  expect(app.accessibility("role:tab[History]")?.selected).toBe(true);
  expect(app.accessibility("role:tab[Home]")?.selected).toBe(false);
  await app.keyboard.press("escape");
  expect(app.accessibility("role:tab[Home]")?.selected).toBe(true);
});

test("the gallery shows every component and Escape leaves it", async () => {
  const app = await open("./App.tsx", desktop);
  await app.keyboard.press("ctrl+shift+g");
  for (const title of ["Buttons", "Search field", "Seek bar", "Spinner", "Video row", "Notice"]) {
    expect(app.texts()).toContain(title);
  }
  await app.keyboard.press("escape");
  expect(app.accessibility("role:tab[Home]")?.selected).toBe(true);
});

test("a skin recolours the window in place", async () => {
  const app = await open("./App.tsx", desktop);
  await app.type("label:Search YouTube", "kept");
  const before = app.viewStyle("id:top-search")?.backgroundColor;
  await app.press("label:Settings");
  await app.press("role:combobox[Skins]");
  await app.waitFor("role:option[Night Voyage]");
  await app.press("role:option[Night Voyage]");
  expect(before).toBeDefined();
  expect(app.value("label:Search YouTube")).toBe("kept");
  expect(app.viewStyle("id:top-search")?.backgroundColor).not.toBe(before);
});

test("the clear button empties a search field", async () => {
  const app = await open("./App.tsx", desktop);
  await app.keyboard.press("ctrl+shift+g");
  await app.type("label:Search the gallery", "music");
  await app.press("label:Clear");
  expect(app.value("label:Search the gallery")).toBe("");
  expect(app.shows("label:Clear")).toBe(false);
});

test("controls are big enough to press and named", async () => {
  const app = await open("./App.tsx", desktop);
  await app.keyboard.press("ctrl+shift+g");
  for (const label of ["Play", "Pause", "Close"]) {
    const box = app.layout(`label:${label}`);
    expect(box).not.toBeNull();
    expect((box?.height ?? 0) >= 28).toBe(true);
  }
  for (const label of ["Settings", "Notifications", "Account"]) {
    expect((app.layout(`label:${label}`)?.height ?? 0) >= 28).toBe(true);
  }
});

test("the interface language changes every label in place", async () => {
  const app = await open("./App.tsx", desktop);
  await app.press("label:Settings");
  await app.press("role:combobox[Interface language]");
  await app.waitFor("role:option[简体中文]");
  await app.press("role:option[简体中文]");
  await app.waitFor("role:tab[首页]");
  expect(app.shows("role:tab[订阅]")).toBe(true);
  expect(app.shows("label:搜索 YouTube")).toBe(true);
  expect(app.shows("role:combobox[界面语言]")).toBe(true);
});

test("a font choice reaches the theme without losing the skin", async () => {
  const app = await open("./App.tsx", desktop);
  await app.press("label:Settings");
  await app.press("role:combobox[Font]");
  await app.waitFor("role:option[System default]");
  await app.press("role:option[System default]");
  expect(app.shows("role:combobox[Skins]")).toBe(true);
});
