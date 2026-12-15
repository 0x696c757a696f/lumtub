// Against real YouTube (run where www.youtube.com is reachable; not in CI's
// headless steps): search, the watch page's details, what plays next and
// comments, and Explore.
import { expect, open, test } from "nsh/test";

const desktop = { platform: "windows", width: 1280, height: 800 } as const;
const LONG = { timeout: 30_000 };
const VIEWS = / views$/;

test("search finds videos and a video opens with its details", async () => {
  const app = await open("../App.tsx", desktop);
  await app.type("label:Search YouTube", "gregorian chant");
  await app.submit("label:Search YouTube");
  await app.waitUntil(() => app.texts().some((t) => VIEWS.test(t)), LONG);
  const texts = app.texts();
  const title = texts[texts.findIndex((t) => VIEWS.test(t)) - 1];
  expect(title).toBeTruthy();
  await app.press(`text:${title}`);
  await app.waitFor("role:tab[Up next]", LONG);
  await app.waitUntil(() => app.texts().filter((t) => VIEWS.test(t)).length > 3, LONG);
  await app.press("role:tab[Comments]");
  await app.wait(5000);
  console.log(app.texts().slice(0, 120).join(" | "));
});

test("explore lists a zone's videos", async () => {
  const app = await open("../App.tsx", desktop);
  await app.press("role:tab[Explore]");
  await app.waitUntil(() => app.texts().some((t) => VIEWS.test(t)), LONG);
});
