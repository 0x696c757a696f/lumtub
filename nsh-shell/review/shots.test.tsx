// Pictures of the pages for review, written to shots/ (git-ignored): light
// and dark, Mint and another skin. Needs a real window, which draws them:
// `nsh test review/shots.test.tsx --target windows` (a headless run draws nothing).
import {open, test} from 'nsh/test';

const desktop = {platform: 'windows', width: 1280, height: 800} as const;

for (const scheme of ['light', 'dark'] as const) {
  test(`pictures in ${scheme}`, async () => {
    const app = await open('../App.tsx', {...desktop, colorScheme: scheme});
    await app.wait(4000);
    await app.screenshot(`shots/home-${scheme}.png`);
    await app.type('label:Search YouTube', 'lofi');
    await app.submit('label:Search YouTube');
    await app.wait(4000);
    await app.screenshot(`shots/search-${scheme}.png`);
    await app.keyboard.press('ctrl+shift+g');
    await app.screenshot(`shots/gallery-mint-${scheme}.png`);
    await app.press('label:Settings');
    await app.press('label:Skins');
    await app.waitFor('text:Night Voyage');
    await app.screenshot(`shots/skins-page-${scheme}.png`);
    await app.press('text:Night Voyage');
    await app.press('role:tab[Home]');
    await app.wait(2000);
    await app.screenshot(`shots/home-night-voyage-${scheme}.png`);
    await app.press('label:Settings');
    await app.press('label:Skins');
    await app.waitFor('text:Mint');
    await app.press('text:Mint');
    await app.press('label:Settings');
  });

  // The language list opens in a pop-up the test cannot read on a real
  // platform, so each language is chosen before the app opens.
  for (const [tag, settings] of [
    ['zh-Hans', '设置'],
    ['ja', '設定'],
  ]) {
    test(`settings in ${tag}, ${scheme}`, async () => {
      const app = await open('../App.tsx', {
        ...desktop,
        colorScheme: scheme,
        storage: {language: tag},
      });
      await app.press(`label:${settings}`);
      await app.wait(1000);
      await app.screenshot(`shots/settings-${tag}-${scheme}.png`);
    });
  }
}
