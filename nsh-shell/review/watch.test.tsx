// The watch page's controls over the picture, headless: run with
// LUMTUB_NSH_BENCH_VIDEO naming any file, which opens it at start
// (ext/lumtub-native/src/bench.rs), as the CI does.
import {expect, open, test, type App, type LayoutTreeNode} from 'nsh/test';

const desktop = {platform: 'windows', width: 1100, height: 720} as const;

test('the controls lie over the picture and hide nothing of the page', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  const picture = app.layout('id:picture');
  const play = app.layout('label:Play (Space)');
  expect(picture).not.toBeNull();
  expect(play).not.toBeNull();
  const inside = (b: NonNullable<typeof play>) =>
    b.y >= picture!.y && b.y + b.height <= picture!.y + picture!.height + 0.5;
  expect(inside(play!)).toBe(true);
  for (const label of [
    'Mute (M)',
    'Fill the window (W)',
    'Fullscreen (F)',
    'Theater mode (T)',
    'Speed',
  ]) {
    const box = app.layout(`label:${label}`);
    expect(box).not.toBeNull();
    expect(inside(box!)).toBe(true);
  }
});

test('filling the window drops the frame and Escape brings it back', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  expect(app.shows('role:tab[Home]')).toBe(true);
  await app.press('label:Fill the window (W)');
  expect(app.shows('role:tab[Home]')).toBe(false);
  expect(app.shows('label:Search YouTube')).toBe(false);
  await app.keyboard.press('escape');
  expect(app.shows('role:tab[Home]')).toBe(true);
});

test("theater mode hides the rail and the top bar, which the window's top edge brings back", async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Theater mode (T)');
  const framed = app.layout('id:picture')!;
  await app.press('label:Theater mode (T)');
  expect(app.shows('role:tab[Home]')).toBe(false);
  expect(app.shows('label:Exit theater mode (T)')).toBe(true);
  expect(app.layout('id:top-bar')!.height).toBe(4);
  expect(app.layout('id:picture')!.y).toBeLessThan(framed.y - 40);
  await app.hover('id:top-bar');
  await app.wait(300);
  expect(app.layout('id:top-bar')!.height).toBeGreaterThanOrEqual(60);
  await app.hover('label:Exit theater mode (T)');
  await app.wait(300);
  expect(app.layout('id:top-bar')!.height).toBe(4);
  await app.press('label:Exit theater mode (T)');
  expect(app.layout('id:top-bar')!.height).toBeGreaterThanOrEqual(60);
});

test("the speed menu offers the app's speeds", async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Speed');
  await app.press('label:Speed');
  for (const s of ['0.5X', '1X', '1.5X', '3X'])
    await app.waitFor(`role:option[${s}]`);
  await app.press('role:option[1.5X]');
  expect(app.texts()).toContain('1.5X');
});

test('what plays next has its place on the page', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  expect(app.shows('role:tab[Up next]')).toBe(true);
  expect(app.shows('role:tab[Comments]')).toBe(false);
});

test("the side column's edge is dragged wider and narrower within its limits, and the width is kept", async () => {
  const app = await open('../App.tsx', {...desktop, width: 1500, height: 800});
  await app.waitFor('id:side-edge');
  const kept = () =>
    JSON.parse(app.storage().preferences ?? '{}').sidePanelWidth as
      | number
      | undefined;
  const edge = () => Math.round(app.layout('id:side-edge')!.x);
  const picture = () => Math.round(app.layout('id:picture')!.width);
  const [from, video] = [edge(), picture()];
  await app.drag('id:side-edge', {x: -60, y: 0});
  await app.waitUntil(() => kept() === 460);
  // The column grew towards the video, which gave the room.
  await app.waitUntil(() => edge() === from - 60);
  expect(picture()).toBeLessThan(video);
  await app.drag('id:side-edge', {x: -900, y: 0});
  await app.waitUntil(() => kept() === 640);
  await app.drag('id:side-edge', {x: 1200, y: 0});
  await app.waitUntil(() => kept() === 320);
  await app.waitUntil(() => edge() === from + 80);
  // A window too narrow for a kept width gives the video its room.
  const narrow = await open('../App.tsx', {
    ...desktop,
    width: 1200,
    height: 800,
    storage: {preferences: JSON.stringify({sidePanelWidth: 640})},
  });
  await narrow.waitFor('id:side-edge');
  const column = 1200 - (narrow.layout('id:side-edge')!.x + 4);
  expect(column).toBeLessThan(640);
  expect(column).toBeGreaterThanOrEqual(320);
});

test('keys changed in Settings drive the player, and lights off dims the page', async () => {
  const storage = {
    preferences: JSON.stringify({shortcutKeys: {lightsOff: ['116']}}),
  };
  const app = await open('../App.tsx', {...desktop, storage});
  await app.waitFor('label:Lights off (B)');
  await app.keyboard.press('t');
  await app.waitFor('label:Lights on (B)');
  expect(app.shows('label:Exit theater mode (T)')).toBe(false);
  await app.keyboard.press('b');
  expect(app.shows('label:Lights on (B)')).toBe(true);
  await app.press('label:Lights on (B)');
  expect(app.shows('label:Lights off (B)')).toBe(true);
});

test('with the lights off the way back and the room beside the picture are dark too', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Lights off (B)');
  await app.keyboard.press('b');
  await app.waitFor('label:Lights on (B)');
  const picture = app.layout('id:picture')!;
  const back = app.layout('label:Back >> nth=0')!;
  const darks = Array.from(
    {length: app.count('id:dark')},
    (_, nth) => app.layout(`id:dark >> nth=${nth}`)!,
  );
  const covers = (x: number, y: number) =>
    darks.some(
      d => x >= d.x && x < d.x + d.width && y >= d.y && y < d.y + d.height,
    );
  expect(covers(back.x + 4, back.y + 4)).toBe(true);
  expect(covers(picture.x - 4, picture.y + 40)).toBe(true);
  expect(covers(picture.x + picture.width + 4, picture.y + 40)).toBe(true);
  expect(covers(picture.x + 40, picture.y + picture.height + 8)).toBe(true);
});

test('leaving the watch page keeps the video in the mini player', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  await app.press('role:tab[Home]');
  await app.waitFor('label:Back to the watch page');
  const mini = app.layout('label:Close the mini player and stop playback');
  expect(mini).not.toBeNull();
  expect(mini!.x).toBeGreaterThan(700);
  expect(app.shows('label:Fill the window (W)')).toBe(false);
  await app.press('label:Back to the watch page');
  await app.waitFor('label:Fill the window (W)');
  await app.press('role:tab[Home]');
  await app.press('label:Close the mini player and stop playback');
  expect(app.shows('label:Back to the watch page')).toBe(false);
});

test('the mini player is dragged to another corner, and a short pull leaves it in its own', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  await app.press('role:tab[Home]');
  await app.waitFor('id:mini-player');
  const home = app.layout('id:mini-player')!;
  const picture = home.width / home.height;
  // The picture fills the card to its edges: no stripes beside it.
  expect(app.layout('id:picture')).toMatchObject({
    x: home.x,
    y: home.y,
    width: home.width,
    height: home.height,
  });
  // In the page's bottom right corner, a margin from the window's edge and
  // from the status bar (26 high).
  expect(Math.round(home.x + home.width)).toBe(desktop.width - 12);
  expect(Math.round(home.y + home.height)).toBe(desktop.height - 26 - 12);
  await app.drag('id:mini-player', {x: -500, y: -350});
  await app.waitUntil(() => {
    const now = app.layout('id:mini-player');
    return !!now && now.x < home.x - 300 && now.y < home.y - 200;
  });
  const moved = app.layout('id:mini-player')!;
  expect(Math.abs(moved.width / moved.height - picture)).toBeLessThan(0.01);
  // Too short to reach another corner: it goes back.
  await app.drag('id:mini-player', {x: 60, y: 40});
  await app.waitUntil(() => {
    const now = app.layout('id:mini-player');
    return !!now && now.x === moved.x && now.y === moved.y;
  });
  // A press is still a press, and the corner is kept for the next video.
  await app.press('label:Back to the watch page');
  await app.waitFor('label:Fill the window (W)');
  await app.press('role:tab[Home]');
  await app.waitFor('id:mini-player');
  expect(app.layout('id:mini-player')!.x).toBe(moved.x);
});

test('the buttons of a small window take the place of its subtitles', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  const shown = () => {
    const asked = app
      .nativeCommands('label:Test video >> nth=0')
      ?.filter(c => c.name === 'subtitlesShown');
    return (asked?.at(-1)?.args as {on?: boolean} | undefined)?.on;
  };
  // Over the watch page's own picture they stay, above the bar.
  await app.hover('id:picture');
  expect(shown()).toBe(true);
  await app.press('role:tab[Home]');
  await app.waitFor('id:mini-player');
  await app.hover('label:Back to the watch page');
  await app.waitUntil(() => shown() === false);
  // They come back when the buttons go.
  await app.nativeEvent('label:Test video >> nth=0', 'state', {
    state: 'playing',
  });
  await app.hover('role:tab[Explore]');
  await app.waitUntil(() => shown() === true, {timeout: 8000});
});

test('with the mini player off, leaving the watch page stops the video', async () => {
  const storage = {preferences: JSON.stringify({miniPlayer: false})};
  const app = await open('../App.tsx', {...desktop, storage});
  await app.waitFor('label:Fill the window (W)');
  await app.press('role:tab[Home]');
  expect(app.shows('label:Back to the watch page')).toBe(false);
});

test('More settings opens beside the picture, sets its choices and closes on Escape', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  for (const label of [
    'Keep window on top',
    'Listen only',
    'Mirror',
    'A-B loop',
    'Aspect ratio',
    'Rotate',
    'Zoom',
    'Sleep timer',
    'Screenshot (S)',
    'Reload video',
  ]) {
    await app.waitFor(`label:${label}`);
  }
  await app.press('label:Mirror');
  // SponsorBlock says which way it went, and is kept.
  await app.press('label:SponsorBlock');
  await app.waitFor('text:SponsorBlock turned on');
  expect(JSON.parse(app.storage().preferences ?? '{}').sponsorBlock).toBe(true);
  await app.press('label:SponsorBlock');
  await app.waitFor('text:SponsorBlock turned off');
  expect(app.count('id:seek-segment')).toBe(0);
  await app.nativeEvent('label:Test video >> nth=0', 'progress', {
    position: 10,
    duration: 40,
    buffered: 0,
    time: '0:10',
    length: '0:40',
  });
  await app.press('label:A-B loop');
  await app.waitFor('label:Set point B');
  // The loop is drawn on the seek bar, a second long until B is set.
  await app.waitUntil(() => app.count('id:seek-segment') === 1);
  // It starts where the video is, a fortieth of the bar long.
  const thumb = app.layout('label:Playback progress');
  const loop = app.layout('id:seek-segment');
  expect(loop?.x).toBe(thumb?.x);
  expect(Math.round((loop?.width ?? 0) / 5)).toBe(4);
  // While the thumb is held past the stretch, all of it is drawn as played.
  await app.touch([
    {
      id: 1,
      actions: [
        {type: 'down', target: 'label:Playback progress'},
        {type: 'move', position: {x: 2000, y: 0}},
      ],
    },
  ]);
  await app.waitUntil(
    () => app.layout('id:seek-played')?.width === loop?.width,
  );
  await app.touch([{id: 1, actions: [{type: 'up'}]}]);
  await app.keyboard.press('escape');
  await app.waitFor('label:Keep window on top', {state: 'gone'});
  expect(app.shows('label:Play (Space)')).toBe(true);
});

test('the subtitle list opens from More settings and asks for a subtitle when none is on', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.press('label:Subtitle list');
  await app.waitFor('text:Turn on a subtitle first');
  expect(app.shows('label:Search subtitles')).toBe(true);
  await app.keyboard.press('escape');
  await app.waitFor('label:Search subtitles', {state: 'gone'});
});

test('the subtitle list is one of the tabs beside the video, and its button closes it again', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    width: 1500,
    height: 900,
    modules: {
      'lumtub-native': {
        'Bench.video': {
          source: 1,
          title: 'Test video',
          height: 0,
          codec: '',
          seconds: null,
          qualities: [],
          heatmap: '',
          storyboard: null,
          subtitles: [{kind: 'automatic', language: 'it', name: 'Italian'}],
          audioLanguages: [],
          soundOnly: false,
          note: '',
          software: false,
        },
        'SubtitleList.lines': async () => [
          {start: 0, end: 3, text: 'Ciao', second: null},
        ],
      },
    },
  });
  await app.waitFor('role:tab[Up next]');
  await app.press('role:tab[Up next]');
  await app.press('label:More settings');
  await app.press('label:Subtitles >> nth=0');
  // "Off" is chosen, and there is nothing to wait for.
  await app.waitFor('text:Original: Italian (auto-generated) >> nth=0');
  expect(app.shows('label:Off >> label:Loading…')).toBe(false);
  expect(app.shows('label:Off')).toBe(true);
  await app.press('text:Original: Italian (auto-generated) >> nth=0');
  await app.keyboard.press('escape');
  const list = 'role:button[Subtitle list]';
  await app.waitFor(list);
  await app.press(list);
  await app.waitFor('text:Ciao');
  // The tabs stay above the list, so each leads back.
  expect(app.shows('role:tab[Up next]')).toBe(true);
  await app.press(list);
  await app.waitFor('text:Ciao', {state: 'gone'});
  await app.waitUntil(
    () => app.accessibility('role:tab[Up next]')?.selected === true,
  );
  await app.press(list);
  await app.waitFor('text:Ciao');
  await app.press('role:tab[Up next]');
  await app.waitFor('text:Ciao', {state: 'gone'});
});

test('the video moves beside an open panel and back as it closes', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:More settings');
  const video = () => app.layout('label:Test video >> nth=0')!;
  const before = video();
  await app.press('label:More settings');
  await app.waitUntil(() => video().width < before.width);
  // A panel is 400 points wide.
  await app.waitUntil(() => video().x + video().width === 700);
  expect(video().x).toBe(before.x);
  // The wider subtitle panel in its place, while it slides away.
  await app.press('label:Subtitles >> nth=0');
  await app.waitUntil(() => video().x + video().width === 520);
  await app.waitFor('label:Keep window on top', {state: 'gone'});
  await app.keyboard.press('escape');
  await app.waitUntil(() => video().width === before.width);
});

test('the quality and the codecs never picked are chosen in More settings', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.waitFor('label:Quality');
  const never = () =>
    app.texts()[app.texts().indexOf('Disabled video codecs') + 1];
  const before = never();
  await app.press('label:Disabled video codecs');
  await app.waitFor('role:dialog[Disabled video codecs]');
  await app.press('label:AV1');
  await app.press('role:button[OK]');
  await app.waitFor('role:dialog[Disabled video codecs]', {state: 'gone'});
  expect(never()).not.toBe(before);
});

test('Subtitles in More settings opens the subtitle panel, and from there the style', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.press('label:Subtitles >> nth=0');
  await app.waitFor('label:Keep window on top', {state: 'gone'});
  await app.press('label:Subtitle settings');
  await app.waitFor('text:Restore default style');
  await app.keyboard.press('escape');
  await app.waitFor('text:Restore default style', {state: 'gone'});
});

test('the subtitle panel lists the languages set first and says who translates', async () => {
  const track = (kind: string, language: string, name: string) => ({
    kind,
    language,
    name,
  });
  const app = await open('../App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'Bench.video': {
          source: 1,
          title: 'Test video',
          height: 0,
          codec: '',
          seconds: null,
          qualities: [],
          heatmap: '',
          storyboard: null,
          subtitles: [
            track('automatic', 'it', 'Italian'),
            track('translated', 'en', 'English'),
            track('translated', 'de', 'German'),
          ],
          audioLanguages: [],
          soundOnly: false,
          note: '',
          software: false,
        },
        'Subtitles.translator': 'Google Translate',
      },
    },
  });
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.press('label:Subtitles >> nth=0');
  await app.waitFor('text:Original: Italian (auto-generated)');
  expect(app.shows('text:Interface language: English (Google Translate)')).toBe(
    true,
  );
  await app.press('label:More languages (1) >> nth=0');
  await app.waitFor('text:Auto-translated: Google Translate');
});

test('the two subtitles swapped in the panel are not kept as the languages wanted', async () => {
  const track = (kind: string, language: string, name: string) => ({
    kind,
    language,
    name,
  });
  const app = await open('../App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'Bench.video': {
          source: 1,
          title: 'Test video',
          height: 0,
          codec: '',
          seconds: null,
          qualities: [],
          heatmap: '',
          storyboard: null,
          subtitles: [
            track('uploaded', 'it', 'Italian'),
            track('uploaded', 'pl', 'Polish'),
          ],
          audioLanguages: [],
          soundOnly: false,
          note: '',
          software: false,
        },
      },
    },
  });
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.press('label:Subtitles >> nth=0');
  const kept = () => {
    const {subtitleOriginal, secondarySubtitleLanguageV2} = JSON.parse(
      app.storage().preferences ?? '{}',
    );
    return {subtitleOriginal, secondarySubtitleLanguageV2};
  };
  await app.waitFor('text:Original: Italian');
  await app.press('text:Original: Italian >> nth=0');
  const polish = 'Second subtitle language: Polish';
  await app.press('text:Polish >> nth=1');
  const before = kept();
  expect(before).toEqual({
    subtitleOriginal: true,
    secondarySubtitleLanguageV2: 'pl',
  });
  const across = '(First subtitle ↔ Second subtitle (above))';
  await app.press(`label:${polish} ${across}`);
  await app.waitFor(`label:Original: Italian ${across}`);
  expect(kept()).toEqual(before);
});

test("playback info shows the player's figures and hides again", async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.press('label:Playback info');
  await app.waitFor('text:Resolution');
  for (const label of [
    'Decoding',
    'Frame rate',
    'Dropped frames',
    'Download speed',
  ])
    expect(app.shows(`text:${label}`)).toBe(true);
  await app.press('label:Playback info');
  expect(app.shows('text:Resolution')).toBe(false);
});

test('the cast dialog searches for devices, then says when there are none, and keeps the quality chosen', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Cast');
  await app.press('label:Cast');
  await app.waitFor('text:Searching for devices…');
  expect(app.shows('text:Cast quality')).toBe(true);
  expect(app.shows('text:1080p H.264, which nearly every TV plays')).toBe(true);
  await app.press('label:Cast quality >> nth=0');
  await app.press('role:option[4K (2160p)]');
  await app.waitFor(
    'text:Above 1080p the picture is VP9 or AV1 at up to 60 fps, which needs a newer TV or Chromecast',
  );
  expect(JSON.parse(app.storage().preferences ?? '{}').castMaxHeight).toBe(
    2160,
  );
  await app.waitFor(
    'text:No devices found. Make sure the TV and this computer are on the same network, casting (DLNA or Chromecast) is turned on, and this app is allowed through the Windows firewall.',
    {timeout: 15_000},
  );
  expect(app.shows('text:Searching for devices…')).toBe(false);
  await app.press('role:dialog >> label:Close >> nth=0');
  expect(app.shows('text:Cast quality')).toBe(false);
});

test('the cast dialog sends only the sound when the Audio only switch is on, and keeps it', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Cast');
  await app.press('label:Cast');
  await app.waitFor('text:Send only the sound, without the picture');
  expect(JSON.parse(app.storage().preferences ?? '{}').castAudioOnly).not.toBe(
    true,
  );
  await app.press('label:Audio only');
  await app.waitUntil(
    () => JSON.parse(app.storage().preferences ?? '{}').castAudioOnly === true,
  );
  await app.press('label:Audio only');
  await app.waitUntil(
    () => JSON.parse(app.storage().preferences ?? '{}').castAudioOnly === false,
  );
  await app.press('role:dialog >> label:Close >> nth=0');
});

test('speakers in the cast dialog are marked audio only and ticked to play together', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {pretendCastDevices: '1'},
  });
  await app.waitFor('label:Cast');
  await app.press('label:Cast');
  await app.waitFor('text:Test Speaker B');
  // A TV has a format to choose; a speaker group of one device says audio only.
  expect(app.shows('text:Chromecast')).toBe(true);
  expect(app.shows('text:Chromecast · Audio only')).toBe(true);
  expect(app.shows('text:AirPlay · Audio only')).toBe(true);
  // The AirPlay 2 speakers have a box each, the TV and the Cast speaker none.
  expect(app.shows('role:checkbox[Test Speaker A]')).toBe(true);
  expect(app.shows('role:checkbox[Test Speaker B]')).toBe(true);
  expect(app.shows('role:checkbox[Test TV]')).toBe(false);
  expect(app.shows('role:checkbox[Test Cast speaker]')).toBe(false);
  expect(app.shows('text:Play on 2 speakers')).toBe(false);
  await app.press('role:checkbox[Test Speaker A]');
  expect(app.shows('text:Play on 1 speakers')).toBe(false);
  await app.press('role:checkbox[Test Speaker B]');
  await app.waitFor('text:Play on 2 speakers');
  await app.press('role:checkbox[Test Speaker A]');
  await app.waitUntil(() => !app.shows('text:Play on 2 speakers'));
  await app.press('role:dialog >> label:Close >> nth=0');
});

test('picture in picture makes the window a small picture and Escape puts it back', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Picture in picture');
  const before = app.window('main').state()!.bounds;
  await app.press('label:Picture in picture');
  await app.waitFor('label:Leave picture in picture');
  const small = app.window('main').state()!.bounds;
  // A window manager may round the size to the picture's ratio.
  expect(
    Math.abs(Math.min(small.size.width, small.size.height) - 280) <= 4,
  ).toBe(true);
  expect(app.shows('role:tab[Home]')).toBe(false);
  expect(app.shows('label:More settings')).toBe(false);
  for (const label of ['Back 10 s', 'Forward 10 s', 'Playback progress'])
    expect(app.shows(`label:${label}`)).toBe(true);
  await app.keyboard.press('escape');
  expect(app.shows('role:tab[Home]')).toBe(true);
  await app.waitUntil(
    () => app.window('main').state()!.bounds.size.width === before.size.width,
  );
  expect(app.window('main').state()!.bounds.size).toEqual(before.size);
});

test('the key P opens picture in picture where it was left the time before', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.keyboard.press('p');
  await app.waitFor('label:Leave picture in picture');
  await app.keyboard.press('p');
  await app.waitFor('role:tab[Home]');
  const kept = () =>
    JSON.parse(app.storage().preferences ?? '{}').pipPlace as string;
  await app.waitUntil(() => /^[\d.-]+( [\d.-]+){3}$/.test(kept()));
  const again = await open('../App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({pipPlace: '40 50 640 360'})},
  });
  await again.waitFor('label:Play (Space)');
  await again.keyboard.press('p');
  await again.waitFor('label:Leave picture in picture');
  expect(Math.round(again.window('main').state()!.bounds.size.width)).toBe(640);
});

test('a window its video fills takes the shape of the video, then its own again', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.nativeEvent('label:Test video >> nth=0', 'aspect', {
    aspect: 4 / 3,
    fps: 25,
  });
  const size = () => app.window('main').state()!.contentBounds.size;
  const before = size();
  await app.press('label:Fill the window (W)');
  await app.waitUntil(
    () => Math.abs(size().width / size().height - 4 / 3) < 0.02,
  );
  await app.keyboard.press('escape');
  await app.waitUntil(() => size().width === before.width);
  expect(size()).toEqual(before);
});

test('the wheel over the picture changes the volume and a right click fills the window, as Settings say', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {
      preferences: JSON.stringify({wheelGesture: 'volume', volumeStep: 5}),
    },
  });
  await app.waitFor('label:Play (Space)');
  await app.wheel('id:picture', {y: 120});
  await app.waitFor('text:95%');
  await app.rightClick('id:picture');
  await app.waitUntil(() => !app.shows('role:tab[Home]'));
});

test('bullet chat turns on and is set beside the picture, kept with the preferences', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Turn on bullet chat');
  await app.press('label:Turn on bullet chat');
  await app.press('label:Bullet chat settings');
  await app.waitFor('label:Show bullet chat');
  await app.press('text:Top quarter');
  await app.press('label:Show Super Chats and memberships');
  await app.press('label:Merge repeated messages');
  // One drag goes all the way: the slider is not made anew under it.
  await app.drag('role:adjustable[Opacity]', {x: -1000, y: 0});
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.danmaku).toEqual({
    enabled: true,
    opacity: 0.2,
    size: 52,
    seconds: 16,
    area: 0.25,
    paid: false,
    comments: true,
    version: 4,
  });
  expect(kept.danmakuMerge).toBe(true);
  await app.keyboard.press('escape');
  await app.waitFor('label:Show bullet chat', {state: 'gone'});
  await app.keyboard.press('shift+d');
  await app.waitFor('label:Turn on bullet chat');
});

test('theater mode in a wide window keeps what plays next beside the video, folded and unfolded', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Theater mode (T)');
  await app.press('label:Theater mode (T)');
  await app.waitFor('label:Collapse');
  expect(app.shows('role:tab[Up next]')).toBe(true);
  await app.press('label:Collapse');
  expect(app.shows('label:Collapse')).toBe(false);
  await app.press('label:Expand');
  await app.waitFor('label:Collapse');
});

test('a subtitle line is left to the player until a learning dictionary is ready to look its words up', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.nativeEvent('label:Test video >> nth=0', 'subText', {
    text: '你好世界',
  });
  expect(app.shows('text:你好世界')).toBe(false);
});

test('the learning drawer opens beside the picture from its edge, shows its tabs and closes', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.press('id:picture >> label:Learning');
  await app.waitFor('role:tab[Four steps]');
  // A panel as high as the window at its far edge, not a card in the picture.
  const first = app.layout('role:tab[Four steps]');
  const last = app.layout('role:tab[Subtitles]');
  expect(first?.x).toBeGreaterThanOrEqual(desktop.width - 400);
  expect((last?.x ?? 0) + (last?.width ?? 0)).toBe(desktop.width - 12);
  // The four steps are laid out, with the way to start.
  expect(app.shows('text:Start studying')).toBe(true);
  expect(app.shows('text:Listen blind')).toBe(true);
  await app.press('role:tab[Subtitles]');
  // Without a subtitle there are no key lines, only how they behave.
  expect(app.shows('text:Key lines of this video')).toBe(false);
  const pauses = 'role:switch[Pause after each line]';
  expect(app.accessibility(pauses)?.checked).toBe('false');
  await app.press(pauses);
  expect(app.accessibility(pauses)?.checked).toBe('true');
  await app.press(pauses);
  await app.press('role:tab[Words in this video]');
  expect(app.shows('text:How much you understand')).toBe(false);
  expect(app.shows('text:Vocabulary book')).toBe(true);
  await app.press('role:dialog >> label:Close >> nth=0');
  await app.waitUntil(() => !app.shows('role:tab[Four steps]'));
});

test('the line buttons wait for a subtitle, and a line stepped with no list leaves the player alone', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.nativeEvent('label:Test video >> nth=0', 'subText', {
    text: '你好世界',
  });
  await app.nativeEvent('label:Test video >> nth=0', 'secondText', {
    text: 'Hello world',
  });
  for (const label of [
    'Previous line',
    'Replay this line',
    'Next line',
    'Record yourself saying this line',
  ]) {
    expect(app.shows(`label:${label}`)).toBe(false);
  }
  await app.keyboard.press('d');
  expect(app.shows('label:Play (Space)')).toBe(true);
});

const phone = {
  platform: 'android',
  width: 360,
  height: 740,
  safeArea: {top: 24, bottom: 16},
} as const;

test('on a phone the video lies across the top, a finger drives it and back leaves a mini player', async () => {
  const app = await open('../App.tsx', phone);
  await app.waitFor('id:touch-surface');
  expect(app.shows('label:Search YouTube')).toBe(false);
  expect(app.shows('role:tab[Home]')).toBe(false);
  const picture = app.layout('id:picture');
  expect(picture?.y).toBeGreaterThanOrEqual(24);
  expect(picture?.width).toBe(360);
  // A double tap in the middle pauses or plays.
  const tap = {type: 'down', target: 'id:touch-surface'} as const;
  await app.touch([{id: 1, actions: [tap, {type: 'up'}]}]);
  await app.touch([{id: 1, actions: [tap, {type: 'up'}]}]);
  await app.waitUntil(() =>
    app.texts().some(t => t === 'Pause' || t === 'Play'),
  );
  // At a side it steps, and a tap right after goes further.
  await app.nativeEvent('label:Test video >> nth=0', 'progress', {
    position: 30,
    duration: 600,
    buffered: 40,
  });
  await app.wait(700);
  const side = (x: number) =>
    app.touch([
      {
        id: 1,
        actions: [{...tap, position: {x, y: 100}}, {type: 'up'}],
      },
    ]);
  await side(330);
  await side(330);
  await app.waitFor('text:Forward 5 s');
  await side(330);
  await app.waitFor('text:Forward 10 s');
  await app.wait(700);
  await side(20);
  await side(20);
  await app.waitFor('text:Back 5 s');
  await app.wait(700);
  // A sideways swipe seeks, naming where to.
  await app.wait(400);
  await app.touch([
    {
      id: 1,
      actions: [
        {...tap, position: {x: 60, y: 100}},
        {type: 'move', position: {x: 160, y: 100}},
        {type: 'move', position: {x: 260, y: 100}},
        {type: 'up'},
      ],
    },
  ]);
  await app.waitUntil(() => app.texts().some(t => / \/ /.test(t)));
  await app.back();
  await app.waitFor('role:tab[Home]');
  const bar = app.layout('label:Close the mini player and stop playback');
  expect(bar).not.toBeNull();
  expect((bar?.y ?? 0) + (bar?.height ?? 0)).toBeLessThanOrEqual(740);
  await app.press('label:Close the mini player and stop playback');
  expect(app.shows('id:touch-surface')).toBe(false);
});

test("an iPhone's bar is the compact one: play, the seek bar, the time and fullscreen, the rest in the top bar", async () => {
  const app = await open('../App.tsx', {
    platform: 'ios',
    width: 393,
    height: 852,
  });
  await app.waitFor('id:touch-surface');
  await app.waitFor('label:Fullscreen (F)');
  for (const label of [
    'Mute (M)',
    'Speed',
    'Quality',
    'Fill the window (W)',
    'Theater mode (T)',
    'Lights off (B)',
  ]) {
    expect(app.shows(`label:${label}`)).toBe(false);
  }
  const picture = app.layout('id:picture')!;
  const play =
    app.layout('label:Play (Space)') ?? app.layout('label:Pause (Space)');
  const full = app.layout('label:Fullscreen (F)')!;
  expect(play).not.toBeNull();
  expect(Math.abs(play!.y - full.y)).toBeLessThan(8);
  for (const label of ['Cast', 'More settings']) {
    const box = app.layout(`label:${label}`)!;
    expect(box.y + box.height).toBeLessThanOrEqual(
      picture.y + picture.height / 2,
    );
  }
  // The Learning handle is a narrow tab on the picture's edge, not a
  // button of words.
  const handle = app.layout('label:Learning')!;
  expect(handle.width).toBeLessThanOrEqual(48);
  expect(handle.x + handle.width).toBeGreaterThanOrEqual(393 - 1);
});

/** Whether the picture cuts off what lies past its edges. */
function pictureClips(app: App): boolean | undefined {
  const find = (nodes: LayoutTreeNode[]): LayoutTreeNode | undefined => {
    for (const node of nodes) {
      const found = node.testID === 'picture' ? node : find(node.children);
      if (found) return found;
    }
    return undefined;
  };
  return find(app.layoutTree())?.clips;
}

/** The video's own view in the tree. */
function videoView(app: App): LayoutTreeNode | undefined {
  const find = (nodes: LayoutTreeNode[]): LayoutTreeNode | undefined => {
    for (const node of nodes) {
      const found =
        node.type === 'native' && node.label?.startsWith('Test video')
          ? node
          : find(node.children);
      if (found) return found;
    }
    return undefined;
  };
  return find(app.layoutTree());
}

// The system lays the video over the page and rounds its corners only for
// a view that clips: without it the picture's square corners stood out of
// the round bars drawn over it.
test('the video is cut to its round corners, in its frame and in the mini player', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  const video = 'label:Test video >> nth=0';
  expect(videoView(app)?.clips).toBe(true);
  expect(app.viewStyle(video)?.cornerRadii?.[0]).toBeGreaterThan(0);
  await app.press('role:tab[Home]');
  await app.waitFor('label:Back to the watch page');
  expect(videoView(app)?.clips).toBe(true);
  expect(app.viewStyle(video)?.cornerRadii?.[2]).toBeGreaterThan(0);
});

// Hidden, the top bar lies its own height above the picture and the bottom
// one under it: over the status bar and the tabs on a phone unless the
// picture cuts them off. A headless run sees no slide, only who clips.
test('the picture cuts off the bars that slid out of it, on a phone and in theater mode', async () => {
  const phone = await open('../App.tsx', {
    platform: 'ios',
    width: 393,
    height: 852,
    safeArea: {top: 59, bottom: 34},
  });
  await phone.waitFor('id:touch-surface');
  await phone.waitFor('label:Fullscreen (F)');
  expect(pictureClips(phone)).toBe(true);
  phone.dispose();
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Theater mode (T)');
  expect(pictureClips(app)).toBe(true);
  await app.press('label:Theater mode (T)');
  await app.waitFor('label:Exit theater mode (T)');
  expect(pictureClips(app)).toBe(true);
});

test('on an iPhone the tabs sit right under the picture, the Overview first', async () => {
  const app = await open('../App.tsx', {
    platform: 'ios',
    width: 393,
    height: 852,
  });
  await app.waitFor('id:touch-surface');
  await app.waitFor('role:tab[Overview]');
  expect(app.shows('role:tab[Up next]')).toBe(false);
  const picture = app.layout('id:picture')!;
  const tab = app.layout('role:tab[Overview]')!;
  expect(tab.y).toBeGreaterThanOrEqual(picture.y + picture.height - 1);
  expect(tab.y - (picture.y + picture.height)).toBeLessThan(4);
  expect(tab.height).toBe(48);
  // What plays next is in the Overview, under the details.
  expect(app.shows('text:Up next')).toBe(true);
});

test('on an iPhone the details put the channel row above the title', async () => {
  const app = await open('../App.tsx', {
    platform: 'ios',
    width: 390,
    height: 844,
  });
  await app.waitFor('id:touch-surface');
  const channel = app.layout('text:YouTube');
  const title = app.layout('label:Expand');
  expect(channel).not.toBeNull();
  expect(title).not.toBeNull();
  expect(channel!.y + channel!.height).toBeLessThanOrEqual(title!.y);
});

test("a TV's player fills the screen with one row of large round buttons, choices open as sheets and Back closes it", async () => {
  const app = await open('../App.tsx', {
    platform: 'android',
    width: 1920,
    height: 1080,
    storage: {tv: 'on'},
  });
  await app.waitUntil(
    () => app.shows('role:button[Pause]') || app.shows('role:button[Play]'),
  );
  // None of the desktop's bars, rail or window buttons.
  expect(app.shows('label:Search YouTube')).toBe(false);
  expect(app.shows('role:tab[Home]')).toBe(false);
  expect(app.shows('label:Fill the window (W)')).toBe(false);
  const picture = app.layout('id:picture');
  expect(picture?.width).toBe(1920);
  const play =
    app.layout('role:button[Pause]') ?? app.layout('role:button[Play]');
  let last = 0;
  for (const box of [
    play,
    app.layout('role:button[Subtitles]'),
    app.layout('role:button[Turn on bullet chat]'),
    app.layout('role:button[Speed]'),
    app.layout('role:button[Quality]'),
    app.layout('role:button[More settings]'),
  ]) {
    expect(box).not.toBeNull();
    expect(box!.width).toBeGreaterThanOrEqual(56);
    expect(box!.height).toBeGreaterThanOrEqual(56);
    expect(box!.x).toBeGreaterThan(last);
    expect(box!.x).toBeGreaterThanOrEqual(48);
    expect(box!.y).toBe(play!.y);
    expect(box!.y + box!.height).toBeLessThanOrEqual(1080 - 27);
    last = box!.x;
  }
  // A speed is picked from a sheet of tall rows.
  await app.press('role:button[Speed]');
  await app.waitFor('role:radio[1.5X]');
  expect(app.layout('role:radio[1.5X]')!.height).toBeGreaterThanOrEqual(56);
  await app.press('role:radio[1.5X]');
  await app.waitFor('role:radio[1.5X]', {state: 'gone'});
  await app.press('role:button[Speed]');
  await app.waitFor('role:radio[1.5X]');
  expect(app.accessibility('role:radio[1.5X]')?.selected).toBe(true);
  await app.back();
  await app.waitFor('role:radio[1.5X]', {state: 'gone'});
  // Back closes the video as a whole: the side menu's page is back.
  await app.back();
  await app.waitFor('role:tab[Home]');
  expect(app.shows('role:button[Speed]')).toBe(false);
});

test('the player has its controls while the video is fetched, off where they cannot act yet', async () => {
  const app = await open('./waiting-app.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  for (const label of [
    'Play (Space)',
    'Mute (M)',
    'Turn on bullet chat',
    'Subtitles',
    'Speed',
    'Quality',
    'Cast',
    'Picture in picture',
    'More settings',
  ]) {
    expect([label, app.accessibility(`label:${label}`)?.disabled]).toEqual([
      label,
      true,
    ]);
  }
  for (const label of ['Theater mode (T)', 'Fullscreen (F)']) {
    expect(app.accessibility(`label:${label}`)?.disabled).not.toBe(true);
  }
});

test('the volume slider opens beside its button, under the pointer or for a while after a press', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Mute (M)');
  const width = () => app.layout('id:volume')?.width ?? 0;
  expect(width()).toBe(0);
  await app.hover('label:Mute (M)');
  await app.waitUntil(() => width() === 96);
  await app.hover('label:Speed');
  await app.waitUntil(() => width() === 0);
  await app.press('label:Mute (M)');
  await app.waitUntil(() => width() === 96);
  await app.hover('label:Speed');
  await app.waitFor('label:Unmute (M)');
  expect(width()).toBe(96);
  await app.wait(4200);
  await app.waitUntil(() => width() === 0);
});

test('the keyboard opens the volume slider as it reaches it', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Mute (M)');
  const width = () => app.layout('id:volume')?.width ?? 0;
  for (let i = 0; i < 60 && width() === 0; i++) await app.keyboard.press('tab');
  await app.waitUntil(() => width() === 96);
});

test('a desktop shows the lock in full screen, and it holds the picture', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fullscreen (F)');
  expect(app.shows('label:Lock')).toBe(false);
  await app.press('label:Fullscreen (F)');
  await app.waitFor('label:Lock');
  await app.press('label:Lock');
  await app.waitFor('label:Unlock');
  expect(app.shows('label:Fullscreen (F)')).toBe(false);
  await app.press('label:Unlock');
  await app.waitFor('label:Lock');
});

test('a tablet shows the lock only once the picture was touched', async () => {
  const app = await open('../App.tsx', {
    platform: 'android',
    width: 1194,
    height: 834,
  });
  await app.waitFor('id:touch-surface');
  expect(app.shows('label:Lock')).toBe(false);
  await app.touch([
    {
      id: 1,
      actions: [{type: 'down', target: 'id:touch-surface'}, {type: 'up'}],
    },
  ]);
  await app.waitFor('label:Lock');
});

test("turning a phone sideways plays full screen without the system's bars, upright leaves it, and the mini player swipes up and down", async () => {
  let bare = false;
  const app = await open('../App.tsx', {
    ...phone,
    modules: {
      'lumtub-native': {
        'Phone.hideBars': async (hidden: boolean) => void (bare = hidden),
      },
    },
  });
  await app.waitFor('id:touch-surface');
  expect(bare).toBe(false);
  await app.setViewport(740, 360);
  await app.waitUntil(() => app.layout('id:picture')?.height === 360);
  expect(bare).toBe(true);
  await app.setViewport(360, 740);
  await app.waitUntil(() => (app.layout('id:picture')?.height ?? 360) < 300);
  expect(bare).toBe(false);
  await app.back();
  await app.waitFor('role:tab[Home]');
  const close = 'label:Close the mini player and stop playback';
  // The bar is held unseen for the frame it takes to measure its way in
  // (`arriving`): a finger put down before it shows swipes nothing.
  const swipe = async (dy: number, moves = 2) => {
    await app.waitUntil(
      () => app.viewStyle('id:mini-player')?.effectiveOpacity === 1,
    );
    await app.touch([
      {
        id: 1,
        actions: [
          {
            type: 'down',
            target: 'id:mini-player',
            position: {x: 20, y: 20},
          },
          ...Array.from({length: moves}, (_, at) => ({
            type: 'move' as const,
            position: {x: 20, y: 20 + (dy * (at + 1)) / moves},
          })),
          {type: 'up'},
        ],
      },
    ]);
  };
  await swipe(-200);
  await app.waitFor('id:touch-surface');
  await app.back();
  await app.waitFor(close);
  // A quick swipe that comes as one move counts too.
  await swipe(-200, 1);
  await app.waitFor('id:touch-surface');
  await app.back();
  await app.waitFor(close);
  await swipe(60);
  await app.waitUntil(() => !app.shows(close));
});

test('a key says over the picture what it did', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  for (const [key, said] of [
    ['right', 'Forward 5 s'],
    ['left', 'Back 5 s'],
    ['down', '95%'],
    ['m', 'Mute'],
    ['m', '95%'],
    ['home', 'Start'],
  ]) {
    await app.keyboard.press(key);
    await app.waitFor(`text:${said}`);
  }
  await app.waitUntil(() => !app.shows('text:Start'));
});

test('a video held for its translated subtitles says so', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.nativeEvent('label:Test video >> nth=0', 'held', {on: true});
  await app.waitFor('text:Translating subtitles…');
  await app.nativeEvent('label:Test video >> nth=0', 'held', {on: false});
  expect(app.shows('text:Translating subtitles…')).toBe(false);
});

test('a digit key jumps to that tenth of the video', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  // The length comes with the player's progress.
  await app.nativeEvent('label:Test video >> nth=0', 'progress', {
    position: 0,
    duration: 40,
    buffered: 0,
    time: '0:00',
    length: '0:40',
  });
  await app.keyboard.press('5');
  await app.waitFor('text:50%');
});

test('a mouse button held on the playing picture doubles the speed and is no click', async () => {
  const app = await open('../App.tsx', {...desktop, clock: {}});
  await app.waitFor('label:Play (Space)');
  const hold = () => app.drag('id:picture-press', {x: 0, y: 0}, {hold: 700});
  // Not playing: a hold changes nothing.
  await hold();
  expect(app.shows('text:Playing at 2x')).toBe(false);
  expect(app.shows('label:Play (Space)')).toBe(true);
  await app.nativeEvent('label:Test video >> nth=0', 'state', {
    state: 'playing',
  });
  await app.waitFor('label:Pause (Space)');
  // Only the hold's time passes here: the message, shown for less than a
  // second, is still there when a slow computer gets to look for it.
  app.clock!.pause();
  await hold();
  expect(app.shows('text:Playing at 2x')).toBe(true);
  // Letting go did not pause it, as a click would have.
  expect(app.shows('label:Pause (Space)')).toBe(true);
});

test('a screenshot says where it went and offers its folder', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'Screenshots.path': '/pictures/Lumtub/Test video 0-00.png',
        'Screenshots.image': 'data:image/png;base64,iVBORw0KGgo=',
      },
    },
  });
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.waitFor('label:Screenshot (S)');
  await app.press('label:Screenshot (S)');
  await app.waitFor(
    'text:Screenshot saved: /pictures/Lumtub/Test video 0-00.png',
  );
  expect(app.shows('role:button[Open folder]')).toBe(true);
});

test("Diagnostics shows the playing video's figures, and says when nothing plays", async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  await app.press('label:Settings');
  await app.press('role:tab[Quality & decoding]');
  await app.waitFor('label:Back to the watch page');
  await app.press('label:Playback test');
  await app.waitFor('text:Playing now');
  await app.nativeEvent('label:Test video >> nth=0', 'stats', {
    codec: 'h264',
    width: 1920,
    height: 1080,
    hwdec: 'vaapi-copy',
    pixelFormat: 'nv12',
    fps: 29.97,
    dropped: 2,
    decoderDropped: 1,
  });
  await app.waitFor('text:1920×1080 · 29.97 fps');
  for (const row of [
    'h264',
    'Hardware (vaapi-copy), frames copied back to memory',
    'nv12',
    '1 by the decoder, 2 by the display',
  ])
    expect(app.shows(`text:${row}`)).toBe(true);
  expect(app.shows('text:Nothing is playing.')).toBe(false);
  await app.press('role:button[Close] >> nth=1');
  await app.press('label:Close the mini player and stop playback');
  await app.press('label:Playback test');
  await app.waitFor('text:Nothing is playing.');
});

test('a failure in the middle of a video offers Retry', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  await app.nativeEvent('label:Test video >> nth=0', 'state', {
    state: 'error',
    message: 'boom',
  });
  await app.waitFor('text:/^Playback failed: /');
  await app.press('label:Retry');
  await app.waitUntil(() => !app.shows('label:Retry'));
});

test('a time in a description seeks the video', async () => {
  const app = await open('./linked-app.tsx', desktop);
  await app.waitFor('text:at -1');
  await app.press('text:1:02:03');
  await app.waitFor('text:at 3723');
});

test("a chat message's translate button is there once the pointer is on it", async () => {
  const app = await open('./chat-app.tsx', desktop);
  await app.waitFor('text:Message 2');
  const buttons = () => app.count('role:button[Translation]');
  expect(buttons()).toBe(0);
  await app.hover('text:Message 2');
  await app.waitUntil(() => buttons() === 1);
});

test("a phone's chat keeps clear of the gesture bar and the keyboard", async () => {
  const phone = {
    platform: 'ios',
    width: 393,
    height: 852,
    safeArea: {top: 59, bottom: 34},
  } as const;
  const app = await open('./chat-app.tsx', phone);
  await app.waitFor('text:Message 3');
  const end = () => {
    const input = app.layout('id:chat-input')!;
    return 852 - input.y - input.height;
  };
  expect(end()).toBe(34);
  await app.setKeyboardHeight(336);
  expect(end()).toBe(336);
  await app.setKeyboardHeight(0);
  expect(end()).toBe(34);
  // The picture takes its own width, not a finger's, beside the name.
  const picture = app.layout('role:button[@viewer3]')!;
  const name = app.layout('text:@viewer3')!;
  expect(picture.width).toBe(24);
  expect(name.x - picture.x - picture.width).toBe(8);
  // A message of the chat itself starts where the others do.
  expect(app.layout('text:System message')!.x).toBe(name.x);
});

test('a progress tick lays out nothing of the bars while they are hidden', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  const tick = (position: number) =>
    app.nativeEvent(player, 'progress', {
      position,
      duration: 600,
      buffered: position + 20,
      time: `0:${String(position).padStart(2, '0')}`,
      length: '10:00',
    });
  await app.nativeEvent(player, 'state', {state: 'playing'});
  await tick(1);
  // The thin line takes the bars' place while they are away.
  await app.waitFor('id:thin-line', {timeout: 15000});
  const before = app.workCounts();
  for (let position = 2; position < 12; position++) await tick(position);
  const after = app.workCounts();
  // Only the thin line along the bottom moves: the time and the seek bar
  // behind the picture stay as they were (150 layouts and 20 texts before).
  expect(after.textMeasures - before.textMeasures).toBe(0);
  expect(after.layouts - before.layouts).toBeLessThan(40);
  await app.keyboard.press('space');
  await app.waitFor('id:thin-line', {state: 'gone'});
  await tick(30);
  await app.waitUntil(() => app.texts().some(t => t.startsWith('0:30')));
});

test('the lights come back when a video ends, and go out again as it plays on', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({autoLightsOff: true})},
  });
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  await app.nativeEvent(player, 'state', {state: 'playing'});
  await app.waitFor('label:Lights on (B)');
  await app.nativeEvent(player, 'state', {state: 'ended'});
  await app.waitFor('label:Lights off (B)');
  await app.nativeEvent(player, 'state', {state: 'playing'});
  await app.waitFor('label:Lights on (B)');
  await app.nativeEvent(player, 'state', {state: 'error', message: 'boom'});
  await app.waitFor('label:Lights off (B)');
});

test("a paused mini player's buttons fade once the pointer rests", async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Fill the window (W)');
  await app.press('role:tab[Home]');
  await app.waitFor('id:mini-player');
  await app.hover('id:mini-player');
  const close = 'label:Close the mini player and stop playback';
  const seen = () => app.viewStyle(close)?.effectiveOpacity;
  await app.waitUntil(() => seen() === 1);
  await app.waitUntil(() => seen() === 0, {timeout: 8000});
  await app.hover('label:Back to the watch page');
  await app.waitUntil(() => seen() === 1);
});

test('the player says what it cannot do, and a split live stream reopens at its newest', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  await app.nativeEvent(player, 'notice', {
    text: 'This live stream cannot go back further at this quality',
  });
  await app.waitFor(
    'text:This live stream cannot go back further at this quality',
  );
  await app.nativeEvent(player, 'reconnect', {at: ''});
  expect(app.texts().some(t => t.startsWith('Connection lost'))).toBe(false);
  await app.nativeEvent(player, 'reconnect', {at: '0:12'});
  await app.waitFor('text:Connection lost, reconnecting from 0:12…');
});

/** The learning pack in its free trial's last card. */
const learning = {
  licensed: false,
  unlocked: true,
  inTrial: true,
  trialTotalLeft: 0,
  trialLeft: 0,
  trialFree: 20,
  anyDictionary: true,
  busy: false,
  hoverPause: false,
  revision: 1,
  levels: [],
  packs: [],
  shareCodes: [],
  devices: [],
  voice: '',
  meanings: '',
  englishLevel: -1,
  wordsSaved: 0,
  wordsWeek: 0,
  lookedUp: true,
  guideClosed: true,
};
/** The one word of every line, and its card. */
const word = {
  text: 'Hello',
  reading: null,
  isWord: true,
  language: 'en',
  hard: false,
  known: false,
  saved: false,
  learning: false,
  unknown: false,
  hidden: false,
};
const card = {
  blocked: '',
  language: 'en',
  text: 'Hello',
  speak: 'Hello',
  above: '',
  phonetic: '',
  level: '',
  status: 'new',
  marked: false,
  kept: false,
  canAdd: true,
  entries: [],
  phrases: [],
  brief: null,
  spellings: [],
  formOf: '',
  inflection: '',
  parts: [],
  source: '',
  head: 'hello',
  draftReading: '',
  draftMeaning: '',
  heard: 0,
};

test('the end of the trial is told once, when its last card closes', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({learningMode: true})},
    modules: {
      'lumtub-native': {
        'Learning.start': learning,
        'Learning.state': learning,
        'Learning.revision': learning.revision,
        'Learning.closeTrialCard': true,
        'WordCards.line': [word],
        'WordCards.open': card,
      },
    },
  });
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  await app.nativeEvent(player, 'subText', {text: 'Hello'});
  await app.nativeEvent(player, 'secondText', {text: 'Ciao'});
  await app.waitFor('role:button[Hello]');
  // The app draws both subtitles, the second clear over the first.
  const [first, second] = [
    app.layout('role:button[Hello]')!,
    app.layout('text:Ciao >> nth=0')!,
  ];
  expect(second.y + second.height).toBeLessThanOrEqual(first.y + 1);
  await app.press('role:button[Hello]');
  // The pre-sale's last day follows it while there is one.
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('This is the last free trial lookup')),
  );
  await app.press('label:Close');
  await app.waitFor('text:The free trial is over');
  expect(app.shows('text:From now on, 3 free word lookups a day.')).toBe(true);
});

test("the subtitle list's words open their card beside them, and a right click keeps the line", async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({learningMode: true})},
    modules: {
      'lumtub-native': {
        'Learning.start': {...learning, trialTotalLeft: 20},
        'Learning.state': {...learning, trialTotalLeft: 20},
        'Learning.revision': learning.revision,
        'Learning.closeTrialCard': false,
        'SubtitleList.lines': async () => [
          {start: 0, end: 3, text: 'Hello', second: null},
          {start: 61, end: 65, text: 'Hello there', second: null},
        ],
        'WordCards.line': [word],
        'WordCards.open': {
          ...card,
          phonetic: '/həˈləʊ/',
          brief: {
            first: 'int. 喂',
            more: ['n. 招呼'],
            tags: ['CET-4'],
            phrases: [],
          },
        },
      },
    },
  });
  await app.waitFor('label:More settings');
  await app.press('label:More settings');
  await app.press('label:Subtitle list');
  await app.waitFor('text:01:01');
  // A touch the system takes away, as to scroll, picks no word.
  const hello = 'role:button[Hello] >> nth=0';
  await app.touch([
    {id: 1, actions: [{type: 'down', target: hello}, {type: 'cancel'}]},
  ]);
  await app.wait(500);
  expect(app.viewStyle(hello)?.borderWidths ?? null).toBe(null);
  await app.press('role:button[Hello] >> nth=0');
  await app.waitFor('text:int. 喂');
  // Beside the word: under it here, with no room above, and not over it.
  const [list, beside] = [
    app.layout('role:button[Hello] >> nth=0')!,
    app.layout('label:Read aloud')!,
  ];
  expect(beside.y).toBeGreaterThanOrEqual(list.y + list.height);
  expect(app.shows('text:n. 招呼')).toBe(false);
  await app.press('label:All meanings');
  expect(app.shows('text:n. 招呼')).toBe(true);
  await app.keyboard.press('escape');
  await app.waitFor('text:int. 喂', {state: 'gone'});
  expect(app.shows('label:Search subtitles')).toBe(true);
  await app.hover('text:01:01');
  await app.rightClick('text:01:01');
  await app.press('text:Save as note');
  await app.waitFor('text:Note at 01:01');
});

test("the system's Next and Previous follow what was played and act on it", async () => {
  const before = {
    id: 'abcdefghijk',
    kind: 'video',
    title: 'The one before',
    channel: 'A channel',
    channelId: '',
    live: false,
    members: false,
    length: '1:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('../App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {'Queue.hasPrevious': true, 'Queue.previous': before},
    },
  });
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  const {hasNext, hasPrevious} = app.nativeProps(player)!.props as Record<
    string,
    unknown
  >;
  expect([hasNext, hasPrevious]).toEqual([false, true]);
  await app.nativeEvent(player, 'button', {button: 'previous'});
  await app.waitFor('text:The one before');
});

test('a window nobody sees tells the player, and so does its return', async () => {
  const app = await open('../App.tsx', desktop);
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  const unseen = () =>
    (app.nativeCommands(player) ?? [])
      .filter(c => c.name === 'unseen')
      .map(c => (c.args as {on: boolean}).on);
  await app.setLifecycle('background');
  await app.waitUntil(() => unseen().at(-1) === true);
  await app.setLifecycle('active');
  await app.waitUntil(() => unseen().at(-1) === false);
});

test('in the tray only the sound plays when Settings says so, and the picture comes back', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {
      preferences: JSON.stringify({
        closeToTray: true,
        audioOnlyInBackground: true,
      }),
    },
  });
  await app.waitFor('label:Play (Space)');
  const player = 'label:Test video >> nth=0';
  const audioOnly = () =>
    (app.nativeCommands(player) ?? [])
      .filter(c => c.name === 'audioOnly')
      .map(c => (c.args as {on: boolean}).on);
  await app.window('main').pressClose();
  expect(app.window('main').state()?.visible).toBe(false);
  // A hidden window has no player to ask: what it was sent shows after.
  await app.reopen();
  expect(audioOnly()).toEqual([true, false]);
});
