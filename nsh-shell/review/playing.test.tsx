// Pictures of the watch page while a video plays, written to shots/
// (git-ignored): the picture alone, then with the controls over it. Needs a
// real window and LUMTUB_NSH_BENCH_VIDEO naming a video file, with
// LUMTUB_NSH_BENCH_AUDIO naming its sound when that is a file of its own
// (the screenshots hold NSH's drawing; the picture shows on the screen):
// `nsh test review/playing.test.tsx --target linux` (or windows).
import {expect, open, test} from 'nsh/test';

const desktop = {platform: 'windows', width: 1280, height: 800} as const;

test('pictures of a playing video', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Pause (Space)', {timeout: 20000});
  await app.wait(5000);
  await app.screenshot('shots/playing.png');
  await app.hover('id:picture');
  await app.wait(400);
  expect(app.shows('label:Pause (Space)')).toBe(true);
  expect(app.shows('text:/Playback failed/')).toBe(false);
  await app.screenshot('shots/playing-controls.png');
  // Past the time after which a picture counts as stopped: the run's log
  // must not say that this one was (build.yml reads it).
  await app.wait(12000);
  expect(app.shows('text:/Playback failed/')).toBe(false);
}, 90000);
