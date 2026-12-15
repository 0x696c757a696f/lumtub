// Pictures of the library pages for review, written to shots/ (git-ignored).
// Needs a real window: `nsh test review/pages-shots.test.tsx --target windows`.
import { open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1280, height: 800 } as const;

test("pictures of explore, playlists and downloads", async () => {
  const app = await open("../App.tsx", desktop);
  await app.press("role:tab[Explore]");
  await app.waitFor("role:button[Education]");
  await app.press("role:button[Education]");
  await app.wait(800);
  await app.screenshot("shots/explore.png");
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
