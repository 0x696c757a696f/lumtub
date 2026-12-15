// Pictures of Settings for review, written to shots/ (git-ignored). Needs a
// real window: `nsh test review/settings-shots.test.tsx --target windows`.
import { open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1280, height: 800 } as const;

test("pictures of settings", async () => {
  const app = await open("../App.tsx", desktop);
  await app.press("label:Settings");
  await app.wait(500);
  await app.screenshot("shots/settings-appearance.png");
  await app.press("role:tab[Network]");
  await app.press("role:combobox[Network proxy]");
  await app.waitFor("role:option[Enter manually]");
  await app.press("role:option[Enter manually]");
  await app.wait(300);
  await app.screenshot("shots/settings-network.png");
  await app.press("role:tab[Subtitles & translation]");
  await app.wait(300);
  await app.screenshot("shots/settings-subtitles.png");
});
