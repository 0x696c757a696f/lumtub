// Pictures of Settings for review, written to shots/ (git-ignored). Needs a
// real window: `nsh test review/settings-shots.test.tsx --target windows`.
import {open, test} from 'nsh/test';

const desktop = {platform: 'windows', width: 1280, height: 800} as const;

test('pictures of settings', async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('label:Settings');
  await app.wait(500);
  await app.screenshot('shots/settings-appearance.png');
  await app.press('role:tab[Picture]');
  await app.press('role:button[Custom mpv options]');
  await app.type(
    'label:Custom mpv options >> nth=1',
    'demuxer-readahead-secs=20\nscript=x.lua',
  );
  await app.press('role:button[Save]');
  await app.wait(300);
  await app.screenshot('shots/settings-picture.png');
  await app.press('role:tab[Sound]');
  await app.wait(500);
  await app.screenshot('shots/settings-sound.png');
  await app.press('role:tab[Network]');
  await app.press('role:button[Network proxy]');
  await app.waitFor('role:radio[Enter manually]');
  await app.press('role:radio[Enter manually]');
  await app.wait(300);
  await app.screenshot('shots/settings-network.png');
  await app.press('role:tab[Subtitles & translation]');
  await app.wait(300);
  await app.screenshot('shots/settings-subtitles.png');
});
