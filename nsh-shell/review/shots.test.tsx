// Pictures of the pages for review, written to shots/ (git-ignored): light
// and dark, Mint and another skin. Needs a real window, which draws them:
// `nsh test review/shots.test.tsx --target windows` (a headless run draws nothing).
import { open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1100, height: 720 } as const;

for (const scheme of ["light", "dark"] as const) {
  test(`pictures in ${scheme}`, async () => {
    const app = await open("../App.tsx", { ...desktop, colorScheme: scheme });
    await app.screenshot(`shots/search-${scheme}.png`);
    await app.type("label:Search YouTube", "lofi");
    await app.screenshot(`shots/search-typed-${scheme}.png`);
    await app.keyboard.press("ctrl+shift+g");
    await app.screenshot(`shots/gallery-mint-${scheme}.png`);
    await app.press("role:combobox[Skin]");
    await app.waitFor("role:option[Night Voyage]");
    await app.screenshot(`shots/skin-picker-${scheme}.png`);
    await app.press("role:option[Night Voyage]");
    await app.screenshot(`shots/gallery-night-voyage-${scheme}.png`);
  });
}
