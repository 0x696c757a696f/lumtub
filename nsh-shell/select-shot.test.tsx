import {open, test} from 'nsh/test';

test('select shot', async () => {
  const app = await open('./App.tsx', {platform: 'ios', width: 390, height: 844});
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:combobox[Font]');
  await app.wait(800);
  await app.screenshot('/tmp/select-phone.png');
});
