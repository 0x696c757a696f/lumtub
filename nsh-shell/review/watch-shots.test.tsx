// Pictures of the watch page on a phone and on a desktop, while the video
// loads and while it plays, written to shots/ (git-ignored). Needs a real
// window and LUMTUB_NSH_BENCH_VIDEO naming a video file:
// `nsh test review/watch-shots.test.tsx --target linux`.
import {expect, open, test} from 'nsh/test';

const iphone = {width: 393, height: 852} as const;
const desktop = {width: 1280, height: 800} as const;

test('a phone: the player frame at once, then the compact bar', async () => {
  const app = await open('../App.tsx', iphone);
  await app.setViewport(iphone.width, iphone.height);
  await app.screenshot('shots/watch-phone-loading.png');
  await app.waitFor('label:Pause (Space)', {timeout: 20000});
  await app.wait(500);
  await app.screenshot('shots/watch-phone-playing.png');
  expect(app.shows('label:Mute (M)')).toBe(false);
  expect(app.shows('label:Speed')).toBe(false);
});

test('a desktop: the same layout while loading and playing', async () => {
  const app = await open('../App.tsx', desktop);
  await app.setViewport(desktop.width, desktop.height);
  await app.screenshot('shots/watch-desktop-loading.png');
  await app.waitFor('label:Pause (Space)', {timeout: 20000});
  await app.wait(3000);
  await app.hover('id:picture');
  await app.screenshot('shots/watch-desktop-playing.png');
});
