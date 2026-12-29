// Pictures of the library pages for review, written to shots/ (git-ignored).
// Needs a real window: `nsh test review/pages-shots.test.tsx --target windows`.
import {open, test} from 'nsh/test';

const desktop = {platform: 'windows', width: 1280, height: 800} as const;

test('pictures of explore, playlists and downloads', async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.waitFor('role:button[Education]');
  await app.press('role:button[Education]');
  await app.wait(2500);
  await app.screenshot('shots/explore.png');
  await app.press('role:button[Religion & faith]');
  await app.wait(2500);
  await app.screenshot('shots/explore-faith.png');
  await app.press('role:tab[Playlist]');
  await app.press('role:button[New]');
  await app.type('label:Playlist name', 'Cooking');
  await app.press('role:button[Create]');
  await app.wait(300);
  await app.screenshot('shots/playlists.png');
  await app.press('role:tab[Downloads]');
  await app.wait(300);
  await app.screenshot('shots/downloads.png');
});

test('pictures of a narrow explore page and all its zones', async () => {
  const app = await open('../App.tsx', desktop);
  await app.setViewport(760, 800);
  await app.press('role:tab[Explore]');
  await app.waitFor('label:Scroll right');
  await app.wait(2500);
  await app.screenshot('shots/explore-narrow.png');
  await app.press('label:All');
  await app.wait(400);
  await app.screenshot('shots/explore-all.png');
});

test('pictures of subscriptions with the channel column', async () => {
  const channel = (id: string, name: string) => ({
    id,
    name,
    avatar: '',
    subscribers: '',
    handle: '',
  });
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {
      follows: JSON.stringify([
        channel('UCYO_jab_esuFRV4b17AJtAw', '3Blue1Brown'),
        channel('UCsXVk37bltHxD1rDPwtNM8Q', 'Kurzgesagt – In a Nutshell'),
        channel('UCHnyfMqiRRG1u-2MsSQLbXA', 'Veritasium'),
      ]),
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.wait(6000);
  await app.screenshot('shots/subscriptions.png');
  await app.press('role:button[Veritasium]');
  await app.wait(500);
  await app.screenshot('shots/subscriptions-one.png');
});

test("pictures of a channel's videos, posts, playlists and a playlist", async () => {
  const channel = {
    id: 'UCHnyfMqiRRG1u-2MsSQLbXA',
    name: 'Veritasium',
    avatar: '',
    subscribers: '',
    handle: '',
  };
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {follows: JSON.stringify([channel])},
  });
  await app.press('role:tab[Subscriptions]');
  await app.press('role:button[Veritasium]');
  await app.press('text:Open channel');
  await app.waitFor('label:Popular', {timeout: 30_000});
  await app.wait(2000);
  await app.screenshot('shots/channel.png');
  await app.press('label:Community');
  await app.waitFor('label:View in browser >> nth=0', {timeout: 30_000});
  await app.wait(2000);
  await app.screenshot('shots/channel-posts.png');
  await app.press('label:Playlist >> nth=1');
  await app.waitFor('label:Last video added', {timeout: 30_000});
  await app.wait(2000);
  await app.screenshot('shots/channel-playlists.png');
}, 120_000);

test('pictures of the home page with For you', async () => {
  const video = (
    id: string,
    title: string,
    channel: string,
    channelId: string,
  ) => ({
    video: {
      id,
      kind: 'video',
      title,
      channel,
      channelId,
      seconds: 600,
      views: 1000,
      live: false,
      members: false,
      length: '10:00',
      count: '',
      thumbnail: '',
    },
    at: Date.now(),
  });
  const history = [
    video(
      '6D__H_DO2Xk',
      'iPhone Duo: What We Missed!',
      'Marques Brownlee',
      'UCBJycsmduvYEL83R_U4JriQ',
    ),
    video(
      'aqz-KE-bpKQ',
      'Big Buck Bunny 60fps 4K',
      'Blender',
      'UCSMOQeBJ2RAnuFungnQOxLg',
    ),
  ];
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify(history)},
  });
  await app.waitFor('label:Shuffle', {timeout: 30_000});
  await app.wait(8000);
  await app.screenshot('shots/home-for-you.png');
}, 60_000);

test("pictures of the window bars and the skin's surfaces", async () => {
  const app = await open('../App.tsx', desktop);
  await app.wait(1500);
  await app.screenshot('shots/chrome-home.png');
  await app.press('text:File');
  await app.wait(400);
  await app.screenshot('shots/chrome-menu.png');
  for (const skin of ['onebit', 'platinum', 'aero']) {
    const other = await open('../App.tsx', {...desktop, storage: {skin}});
    await other.wait(1500);
    await other.press(skin === 'aero' ? 'text:File' : 'text:Lumtub >> nth=0');
    await other.wait(400);
    await other.screenshot(`shots/menu-${skin}.png`);
  }
  await app.keyboard.press('escape');
  await app.press('role:tab[Explore]');
  await app.waitFor('role:button[Education]');
  await app.wait(1500);
  await app.screenshot('shots/chrome-explore.png');
});

test("pictures of each skin's own window buttons", async () => {
  for (const skin of [
    'mint',
    'aero',
    'onebit',
    'platinum',
    'silver',
    'pinstripe',
    'chrome',
  ]) {
    const app = await open('../App.tsx', {...desktop, storage: {skin}});
    await app.wait(1500);
    await app.screenshot(`shots/buttons-${skin}.png`);
  }
});

test("pictures of the skins' ornaments and landscapes", async () => {
  for (const skin of ['dunes', 'disc', 'chrome', 'night-voyage', 'holo']) {
    const app = await open('../App.tsx', {...desktop, storage: {skin}});
    await app.wait(2500);
    await app.screenshot(`shots/ornaments-${skin}.png`);
  }
});

test('pictures of skins with pictures and tiles under the window', async () => {
  for (const skin of ['aero', 'hexatron', 'onebit']) {
    const app = await open('../App.tsx', {...desktop, storage: {skin}});
    await app.wait(2500);
    await app.screenshot(`shots/skin-${skin}.png`);
  }
});

test('pictures of the Skins page and a glass skin made clearer', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {skin: 'aero', looks: JSON.stringify({glassOpacity: 0.5})},
  });
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.press('label:Skins');
  await app.wait(2500);
  await app.screenshot('shots/skins-top.png');
  await app.scroll('text:Color schemes', 520);
  await app.wait(1500);
  await app.screenshot('shots/skins-grid.png');
});
