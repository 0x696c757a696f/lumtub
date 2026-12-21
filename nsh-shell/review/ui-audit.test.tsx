// Pictures of every page for review against the Flutter app, written to
// shots/ (git-ignored). Needs a real window: `nsh test ui-audit.test.tsx
// --target linux`. The phone run is made with `touchFirst` patched on.
import {open, test} from 'nsh/test';

/** Set on for the phone run, together with `touchFirst` in form.ts. */
const phone = false;
const size = phone
  ? ({width: 393, height: 852} as const)
  : ({width: 1280, height: 800} as const);
const tag = phone ? 'phone' : 'desktop';

async function start() {
  const app = await open('../App.tsx', size);
  await app.setViewport(size.width, size.height);
  return app;
}

async function tab(app: Awaited<ReturnType<typeof start>>, name: string) {
  await app.press(`role:tab[${name}]`);
  await app.wait(1500);
}

test('main pages', async () => {
  const app = await start();
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-home.png`);
  for (const name of ['Explore', 'Subscriptions']) {
    await tab(app, name);
    await app.screenshot(`shots/audit-${tag}-${name.toLowerCase()}.png`);
  }
  if (phone) {
    await tab(app, 'Library');
    await app.screenshot(`shots/audit-${tag}-library.png`);
    await app.press('role:button[Playlist]');
    await app.wait(500);
    await app.screenshot(`shots/audit-${tag}-playlist.png`);
    await app.press('role:button[Downloads]');
    await app.wait(500);
    await app.screenshot(`shots/audit-${tag}-downloads.png`);
  } else {
    for (const name of ['History', 'Playlist', 'Downloads']) {
      await tab(app, name);
      await app.screenshot(`shots/audit-${tag}-${name.toLowerCase()}.png`);
    }
  }
});

test('settings', async () => {
  const app = await start();
  await app.press('label:Settings');
  await app.wait(800);
  await app.screenshot(`shots/audit-${tag}-settings.png`);
  const categories = phone
    ? ['Appearance', 'Picture', 'Sound', 'Network', 'Subtitles & translation']
    : ['Picture', 'Sound', 'Network', 'Subtitles & translation'];
  for (const name of categories) {
    await app.press(phone ? `text:${name}` : `role:tab[${name}]`);
    await app.wait(700);
    await app.screenshot(
      `shots/audit-${tag}-settings-${name.split(' ')[0].toLowerCase()}.png`,
    );
    if (phone) {
      await app.press('label:Back');
      await app.wait(400);
    }
  }
});

test('search, learning and wander', async () => {
  const app = await start();
  await app.waitFor('label:Search YouTube');
  await app.wait(300);
  await app.screenshot(`shots/audit-${tag}-search-focus.png`);
  await app.type('label:Search YouTube', 'cats');
  await app.wait(1500);
  await app.screenshot(`shots/audit-${tag}-search-typed.png`);
  await app.submit('label:Search YouTube');
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-search-results.png`);
  await tab(app, 'Learning');
  await app.screenshot(`shots/audit-${tag}-learning.png`);
});

for (const scheme of ['light', 'dark'] as const) {
  test(`gallery, ${scheme}`, async () => {
    const app = await open('../App.tsx', {...size, colorScheme: scheme});
    await app.setViewport(size.width, size.height);
    await app.wait(1500);
    await app.keyboard.press('ctrl+shift+g');
    await app.wait(500);
    await app.screenshot(`shots/audit-${tag}-gallery-${scheme}.png`);
    await app.keyboard.press('pagedown');
    await app.wait(400);
    await app.screenshot(`shots/audit-${tag}-gallery-${scheme}-2.png`);
  });
}

test('wander, vocabulary and dark home', async () => {
  const app = await open('../App.tsx', {...size, colorScheme: 'dark'});
  await app.setViewport(size.width, size.height);
  await app.wait(3000);
  await app.screenshot(`shots/audit-${tag}-home-dark.png`);
  await tab(app, 'Explore');
  await app.press('role:button[Wander]');
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-wander-dark.png`);
});

test('a playlist, its dialog and another skin', async () => {
  const app = await start();
  if (phone) {
    await tab(app, 'Library');
    await app.press('role:button[Playlist]');
  } else {
    await tab(app, 'Playlist');
  }
  await app.type('label:New playlist', 'Cooking');
  await app.press('role:button[New]');
  await app.wait(500);
  await app.screenshot(`shots/audit-${tag}-playlists.png`);
  await app.press('label:Settings');
  if (phone) await app.press('text:Appearance');
  await app.press('label:Skins');
  await app.waitFor('text:Night Voyage');
  await app.screenshot(`shots/audit-${tag}-skins.png`);
  await app.press('text:Night Voyage');
  await app.press('role:tab[Home]');
  await app.wait(2000);
  await app.screenshot(`shots/audit-${tag}-home-skin.png`);
});
