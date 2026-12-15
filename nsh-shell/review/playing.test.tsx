// Pictures of the watch page while a video plays, written to shots/
// (git-ignored): the picture alone, then with the controls over it. Needs a
// real window and LUMTUB_NSH_BENCH_VIDEO naming a video file (the
// screenshots hold NSH's drawing; the picture shows on the screen):
// `nsh test review/playing.test.tsx --target linux` (or windows).
import { expect, open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1280, height: 800 } as const;

test("pictures of a playing video", async () => {
  const app = await open("../App.tsx", desktop);
  await app.waitFor("label:Pause (Space)", { timeout: 20000 });
  await app.wait(5000);
  await app.screenshot("shots/playing.png");
  await app.hover("id:picture");
  await app.wait(400);
  expect(app.shows("label:Pause (Space)")).toBe(true);
  await app.screenshot("shots/playing-controls.png");
});
