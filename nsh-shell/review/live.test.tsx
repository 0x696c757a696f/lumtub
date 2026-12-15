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

test("a channel's tabs, orders, search, posts and playlists", async () => {
  const channel = { id: "UCBJycsmduvYEL83R_U4JriQ", name: "Marques Brownlee", avatar: "", subscribers: "", handle: "" };
  const app = await open("../App.tsx", { ...desktop, storage: { follows: JSON.stringify([channel]) } });
  await app.press("role:tab[Subscriptions]");
  await app.press("label:Marques Brownlee");
  await app.press("text:Open channel");
  await app.waitUntil(() => app.texts().some((t) => VIEWS.test(t)), LONG);
  for (const tab of ["Videos", "Shorts", "Live", "Playlist", "Community"]) expect(app.shows(`label:${tab}`)).toBe(true);
  const firstTitle = () => app.texts()[app.texts().findIndex((t) => VIEWS.test(t)) - 1];
  const latest = firstTitle();
  await app.press("label:Popular");
  await app.waitUntil(() => app.texts().some((t) => VIEWS.test(t)) && firstTitle() !== latest, LONG);
  console.log("popular:", app.texts().filter((t) => VIEWS.test(t)).slice(0, 6).join(", "));
  await app.press("label:Community");
  await app.waitFor("label:View in browser", LONG);
  await app.press("label:Playlist >> nth=1");
  const count = / videos$/;
  await app.waitUntil(() => app.texts().some((t) => count.test(t)), LONG);
  await app.press(`text:${app.texts()[app.texts().findIndex((t) => count.test(t)) + 1]} >> nth=0`);
  await app.waitUntil(() => app.texts().some((t) => t.endsWith("YouTube playlists")), LONG);
  await app.waitUntil(() => app.texts().some((t) => VIEWS.test(t)), LONG);
  await app.keyboard.press("escape");
  await app.waitFor("label:Popular", LONG);
  await app.type("label:Search videos in this channel", "iphone");
  await app.submit("label:Search videos in this channel");
  await app.waitFor('text:Search "iphone"', LONG);
  await app.waitUntil(() => app.texts().some((t) => VIEWS.test(t)), LONG);
  console.log(app.texts().slice(0, 60).join(" | "));
}, 180_000);
