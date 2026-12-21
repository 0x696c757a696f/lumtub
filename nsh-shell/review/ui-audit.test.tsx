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
    await app.press('label:Jump to the end');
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
  await app.press('role:button[New]');
  await app.type('label:Playlist name', 'Cooking');
  await app.press('role:button[Create]');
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

const video = (id: string, title: string) => ({
  id,
  title,
  channel: 'Channel',
  channelId: 'UCaaaaaaaaaaaaaaaaaaaaaa',
  seconds: 600,
  views: 1200,
  live: false,
  members: false,
  length: '10:00',
  count: '',
  thumbnail: '',
});

const seeded = {
  history: JSON.stringify([
    {video: video('aaaaaaaaaaa', 'Half seen'), at: Date.now() - 60000},
    {video: video('bbbbbbbbbbb', 'Seen to the end'), at: Date.now() - 86400000},
  ]),
  progress: JSON.stringify([
    ['aaaaaaaaaaa', [300, 600]],
    ['bbbbbbbbbbb', [600, 600]],
  ]),
  follows: JSON.stringify(
    ['One', 'Two'].map((name, i) => ({
      id: `UC${String(i).repeat(22)}`,
      name,
      avatar: '',
      subscribers: '',
      handle: '',
    })),
  ),
};

test('seeded pages and a video menu', async () => {
  const app = await open('../App.tsx', {...size, storage: seeded});
  await app.setViewport(size.width, size.height);
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-home-seeded.png`);
  await tab(app, 'Subscriptions');
  await app.screenshot(`shots/audit-${tag}-subs-seeded.png`);
  if (phone) {
    await tab(app, 'Library');
    await app.press('role:button[History]');
  } else {
    await tab(app, 'History');
  }
  await app.wait(800);
  await app.screenshot(`shots/audit-${tag}-history-seeded.png`);
  await app.rightClick('text:Half seen');
  await app.wait(600);
  await app.screenshot(`shots/audit-${tag}-video-menu.png`);
  await app.press('text:Downloads >> nth=1');
  await app.wait(1500);
  await app.screenshot(`shots/audit-${tag}-download-dialog.png`);
});

test('postcard and mini player', async () => {
  const app = await start();
  await app.wait(1500);
  await tab(app, 'Explore');
  await app.press('role:button[Wander]');
  await app.press('role:button[Take me somewhere]');
  await app.waitFor('role:button[Postcard]');
  await app.press('role:button[Postcard]');
  await app.waitFor('text:Write a postcard');
  await app.screenshot(`shots/audit-${tag}-postcard.png`);
});

test('search filters and the channel card', async () => {
  const app = await start();
  await app.waitFor('label:Search YouTube');
  await app.type('label:Search YouTube', 'nasa');
  await app.submit('label:Search YouTube');
  await app.wait(2500);
  await app.press('role:button[Channel]');
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-search-channels.png`);
  await app.press('role:button[Playlist]');
  await app.wait(2000);
  await app.press('role:button[All]');
  await app.wait(2000);
  await app.press('label:Sort');
  await app.wait(600);
  await app.screenshot(`shots/audit-${tag}-search-sort-menu.png`);
  await app.press('text:By Views');
  await app.wait(2000);
  await app.screenshot(`shots/audit-${tag}-search-sorted.png`);
});

test('a settings choice', async () => {
  const app = await start();
  await app.press('label:Settings');
  await app.wait(500);
  await app.press(phone ? 'text:Picture' : 'role:tab[Picture]');
  await app.wait(600);
  await app.press('label:Video sync');
  await app.wait(600);
  await app.screenshot(`shots/audit-${tag}-settings-choice.png`);
});

test('learning pages', async () => {
  const app = await start();
  await tab(app, 'Learning');
  await app.press('label:Start the test · 2 min');
  await app.wait(5000);
  await app.screenshot(`shots/audit-${tag}-level-test.png`);
});

test('control states', async () => {
  const app = await start();
  await app.wait(1000);
  await app.keyboard.press('ctrl+shift+g');
  await app.wait(500);
  await app.hover('label:Secondary');
  await app.screenshot(`shots/audit-${tag}-state-hover.png`);
  await app.keyboard.press('tab');
  await app.keyboard.press('tab');
  await app.screenshot(`shots/audit-${tag}-state-focus.png`);
  await app.press('label:Choice');
  await app.wait(400);
  await app.screenshot(`shots/audit-${tag}-state-choice.png`);
  await app.keyboard.press('escape');
  await app.press('text:Menu');
  await app.wait(400);
  await app.screenshot(`shots/audit-${tag}-state-menu.png`);
});

test('settings dialogs', async () => {
  const app = await start();
  await app.press('label:Settings');
  await app.wait(500);
  if (phone) await app.press('text:Appearance');
  await app.press('label:App font');
  await app.wait(600);
  await app.screenshot(`shots/audit-${tag}-settings-font.png`);
});

test('the Legacy look: controls and a settings dialog', async () => {
  const app = await open('../App.tsx', {...size, storage: {skin: ''}});
  await app.setViewport(size.width, size.height);
  await app.wait(1500);
  await app.keyboard.press('ctrl+shift+g');
  await app.wait(500);
  await app.hover('label:Secondary');
  await app.screenshot(`shots/audit-${tag}-m3-controls.png`);
  await app.press('label:Choice');
  await app.wait(400);
  await app.screenshot(`shots/audit-${tag}-m3-choice.png`);
  await app.keyboard.press('escape');
  await app.press('text:Menu');
  await app.wait(400);
  await app.screenshot(`shots/audit-${tag}-m3-menu.png`);
});

test('playlists with items and a channel page', async () => {
  const items = ['aaaaaaaaaaa', 'bbbbbbbbbbb', 'ccccccccccc'].map((id, i) =>
    video(id, `Saved video number ${i + 1}`),
  );
  const storage = {
    ...seeded,
    playlists: JSON.stringify([
      {id: 'favorites', name: '', items},
      {id: 'watch-later', name: '', items: items.slice(0, 1)},
      {id: 'p1', name: 'Cooking', items: items.slice(1)},
    ]),
  };
  const app = await open('../App.tsx', {...size, storage});
  await app.setViewport(size.width, size.height);
  await app.wait(1500);
  if (phone) {
    await tab(app, 'Library');
    await app.press('role:button[Playlist]');
  } else {
    await tab(app, 'Playlist');
  }
  await app.wait(600);
  await app.screenshot(`shots/audit-${tag}-playlists-items.png`);
  await app.press('text:Cooking');
  await app.wait(800);
  await app.screenshot(`shots/audit-${tag}-playlist-open.png`);
  await tab(app, 'Subscriptions');
  await app.press('text:One');
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-channel.png`);
});

test('keyboard focus', async () => {
  for (const [name, storage] of [
    ['skin', {}],
    ['m3', {skin: ''}],
  ] as const) {
    const app = await open('../App.tsx', {...size, storage});
    await app.setViewport(size.width, size.height);
    await app.wait(1500);
    await app.keyboard.press('ctrl+shift+g');
    await app.wait(500);
    for (let i = 1; i <= 6; i++) {
      await app.keyboard.press('tab');
      await app.wait(200);
      if (i >= 3) {
        await app.screenshot(`shots/audit-${tag}-tab-${name}-${i}.png`);
      }
    }
  }
});

test('vocabulary and review', async () => {
  const app = await start();
  await app.wait(1000);
  await tab(app, 'Learning');
  await app.screenshot(`shots/audit-${tag}-learning-words.png`);
  await app.press('label:Vocabulary book');
  await app.waitFor('text:Word states');
  await app.wait(800);
  await app.screenshot(`shots/audit-${tag}-vocabulary.png`);
  await app.keyboard.press('escape');
  await app.wait(500);
  await app.press('label:Start review');
  await app.waitFor('label:Show the answer');
  await app.screenshot(`shots/audit-${tag}-review.png`);
  await app.keyboard.press('space');
  await app.wait(600);
  await app.screenshot(`shots/audit-${tag}-review-answer.png`);
});

test('downloads with items', async () => {
  const app = await start();
  await app.wait(1000);
  await tab(app, 'Downloads');
  await app.screenshot(`shots/audit-${tag}-downloads-empty.png`);
});

test('a TV', async () => {
  const tvSize = {width: 1920, height: 1080} as const;
  const app = await open('../App.tsx', {
    ...tvSize,
    storage: {...seeded, tv: 'on'},
  });
  await app.setViewport(tvSize.width, tvSize.height);
  await app.wait(2500);
  await app.screenshot(`shots/audit-${tag}-tv-home.png`);
  await app.keyboard.press('left');
  await app.wait(500);
  await app.screenshot(`shots/audit-${tag}-tv-menu.png`);
});
