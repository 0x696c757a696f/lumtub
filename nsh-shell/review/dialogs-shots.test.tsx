// Pictures of the cast dialog and the mini player, written to shots/
// (git-ignored). Needs a real window and LUMTUB_NSH_BENCH_VIDEO naming a
// video file: `nsh test review/dialogs-shots.test.tsx --target linux`. The
// phone run is made with `touchFirst` patched on (/tmp/run-shots.sh).
import {open, test} from 'nsh/test';

for (const [name, size] of [
  ['desktop', {width: 1280, height: 800}],
  ['phone', {width: 393, height: 852}],
] as const) {
  test(`the cast dialog and the mini player, ${name}`, async () => {
    const app = await open('../App.tsx', size);
    await app.setViewport(size.width, size.height);
    await app.waitFor('label:Pause (Space)', {timeout: 20000});
    if (name === 'desktop') {
      await app.hover('id:picture');
      await app.press('label:Cast');
      await app.wait(2500);
      await app.screenshot('shots/dialogs-cast.png');
      await app.press('label:Close');
    }
    await app.press(name === 'phone' ? 'label:Back' : 'role:tab[Home]');
    await app.wait(2000);
    await app.screenshot(`shots/dialogs-mini-${name}.png`);
    if (name === 'desktop') {
      await app.hover('label:Close the mini player and stop playback');
      await app.wait(600);
      await app.screenshot('shots/dialogs-mini-hover.png');
    }
  });
}

test('the channel page, offline', async () => {
  const follows = JSON.stringify([
    {
      id: `UC${'0'.repeat(22)}`,
      name: 'One',
      avatar: '',
      subscribers: '',
      handle: '',
    },
  ]);
  const size = {width: 1280, height: 800} as const;
  const app = await open('../App.tsx', {...size, storage: {follows}});
  await app.setViewport(size.width, size.height);
  await app.press('role:tab[Subscriptions]');
  await app.wait(1500);
  await app.press('text:One');
  await app.wait(1500);
  await app.press('role:button[Open channel]');
  await app.wait(2500);
  await app.screenshot('shots/dialogs-channel.png');
});
