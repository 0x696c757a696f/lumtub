// Pictures of the library pages for review, written to shots/ (git-ignored).
// Needs a real window: `nsh test review/pages-shots.test.tsx --target windows`.
import { open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1280, height: 800 } as const;

test("pictures of explore, playlists and downloads", async () => {
  const app = await open("../App.tsx", desktop);
  await app.press("role:tab[Explore]");
  await app.waitFor("role:button[Education]");
  await app.press("role:button[Education]");
  await app.wait(2500);
  await app.screenshot("shots/explore.png");
  await app.press("role:button[Religion & faith]");
  await app.wait(2500);
  await app.screenshot("shots/explore-faith.png");
  await app.press("role:tab[Playlist]");
  await app.clear("label:New playlist");
  await app.type("label:New playlist", "Cooking");
  await app.press("role:button[New]");
  await app.wait(300);
  await app.screenshot("shots/playlists.png");
  await app.press("role:tab[Downloads]");
  await app.wait(300);
  await app.screenshot("shots/downloads.png");
});

test("pictures of a narrow explore page and all its zones", async () => {
  const app = await open("../App.tsx", desktop);
  await app.setViewport(760, 800);
  await app.press("role:tab[Explore]");
  await app.waitFor("label:Scroll right");
  await app.wait(2500);
  await app.screenshot("shots/explore-narrow.png");
  await app.press("label:All");
  await app.wait(400);
  await app.screenshot("shots/explore-all.png");
});
