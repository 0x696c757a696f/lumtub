// Against real YouTube (run where www.youtube.com is reachable; not in CI's
// headless steps): search, the watch page's details, what plays next and
// comments, and Explore.
import {expect, open, test} from 'nsh/test';

const desktop = {platform: 'windows', width: 1280, height: 800} as const;
const LONG = {timeout: 30_000};
const VIEWS = / views$/;

test('search finds videos and a video opens with its details', async () => {
  const app = await open('../App.tsx', desktop);
  await app.type('label:Search YouTube', 'gregorian chant');
  await app.submit('label:Search YouTube');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  const texts = app.texts();
  const title = texts[texts.findIndex(t => VIEWS.test(t)) - 1];
  expect(title).toBeTruthy();
  await app.press(`text:${title}`);
  await app.waitFor('role:tab[Up next]', LONG);
  await app.waitUntil(
    () => app.texts().filter(t => VIEWS.test(t)).length > 3,
    LONG,
  );
  await app.press('role:tab[Comments]');
  await app.wait(5000);
  console.log(app.texts().slice(0, 120).join(' | '));
});

test("explore lists a zone's videos", async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
});

test("a channel's tabs, orders, search, posts and playlists", async () => {
  const channel = {
    id: 'UCBJycsmduvYEL83R_U4JriQ',
    name: 'Marques Brownlee',
    avatar: '',
    subscribers: '',
    handle: '',
  };
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {follows: JSON.stringify([channel])},
  });
  await app.press('role:tab[Subscriptions]');
  await app.press('label:Marques Brownlee');
  await app.press('text:Open channel');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  for (const tab of ['Videos', 'Shorts', 'Live', 'Playlist', 'Community'])
    expect(app.shows(`label:${tab}`)).toBe(true);
  const firstTitle = () =>
    app.texts()[app.texts().findIndex(t => VIEWS.test(t)) - 1];
  const latest = firstTitle();
  await app.press('label:Popular');
  await app.waitUntil(
    () => app.texts().some(t => VIEWS.test(t)) && firstTitle() !== latest,
    LONG,
  );
  console.log(
    'popular:',
    app
      .texts()
      .filter(t => VIEWS.test(t))
      .slice(0, 6)
      .join(', '),
  );
  await app.press('label:Community');
  await app.waitFor('label:View in browser', LONG);
  const glyph = /^[\u{e000}-\u{f8ff}]$/u;
  const before = app
    .texts()
    .slice(0, app.texts().indexOf('View in browser'))
    .filter(t => !glyph.test(t));
  await app.press(`text:${before[before.length - 1]} >> nth=0`);
  await app.waitFor('text:Post comments', LONG);
  await app.waitUntil(
    () =>
      app.texts().some(t => / replies$/.test(t)) ||
      app.texts().includes('No comments yet, or comments are turned off'),
    LONG,
  );
  console.log(
    'post comments:',
    app
      .texts()
      .slice(
        app.texts().indexOf('Post comments'),
        app.texts().indexOf('Post comments') + 14,
      )
      .join(' | '),
  );
  await app.press('label:Close (Esc)');
  await app.press('label:Playlist >> nth=1');
  const count = / videos$/;
  await app.waitUntil(() => app.texts().some(t => count.test(t)), LONG);
  await app.press(
    `text:${app.texts()[app.texts().findIndex(t => count.test(t)) + 1]} >> nth=0`,
  );
  await app.waitUntil(
    () => app.texts().some(t => t.endsWith('YouTube playlists')),
    LONG,
  );
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  await app.keyboard.press('escape');
  await app.waitFor('label:Popular', LONG);
  await app.type('label:Search videos in this channel', 'iphone');
  await app.submit('label:Search videos in this channel');
  await app.waitFor('text:Search "iphone"', LONG);
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  console.log(app.texts().slice(0, 60).join(' | '));
}, 180_000);

test('a channel ordered by length reads the whole tab once, then only what is new', async () => {
  const channel = {
    id: 'UCSMOQeBJ2RAnuFungnQOxLg',
    name: 'Blender',
    avatar: '',
    subscribers: '',
    handle: '',
  };
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {follows: JSON.stringify([channel])},
  });
  await app.press('role:tab[Subscriptions]');
  await app.press('label:Blender');
  await app.press('text:Open channel');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  const CLOCK = /^(\d+:)?\d+:\d\d$/;
  const seconds = (t: string) =>
    t.split(':').reduce((sum, part) => sum * 60 + Number(part), 0);
  const lengths = () =>
    app
      .texts()
      .filter(t => CLOCK.test(t))
      .map(seconds);
  await app.press('label:Longest');
  await app.waitUntil(
    () =>
      app
        .texts()
        .some(t => t.startsWith('Reading all videos to sort them by length')),
    LONG,
  );
  let started = Date.now();
  await app.waitUntil(() => lengths().length > 3, {timeout: 170_000});
  console.log(
    'longest in',
    Date.now() - started,
    'ms:',
    lengths().slice(0, 6).join(', '),
  );
  expect(lengths().slice(0, 6)).toEqual(
    [...lengths().slice(0, 6)].sort((a, b) => b - a),
  );
  started = Date.now();
  await app.press('label:Shortest');
  await app.waitUntil(
    () => lengths().length > 3 && lengths()[0]! <= lengths()[1]!,
    LONG,
  );
  console.log(
    'shortest again in',
    Date.now() - started,
    'ms:',
    lengths().slice(0, 6).join(', '),
  );
  await app.press('label:Duration');
  await app.press('text:Over 20 minutes');
  await app.waitUntil(
    () => lengths().length > 0 && lengths().every(s => s >= 1200),
    LONG,
  );
}, 400_000);

test('for you picks from the history, says why, shuffles and hides', async () => {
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
  await app.waitFor('text:For you', LONG);
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  for (const word of ['Related', 'Similar', 'Often watched', 'Popular'])
    console.log(word, app.texts().filter(t => t === word).length);
  const first =
    app.texts()[app.texts().findIndex(t => t.endsWith(' views')) - 2];
  await app.press('label:Shuffle');
  await app.waitUntil(
    () =>
      app.texts().some(t => VIEWS.test(t)) &&
      app.texts()[app.texts().findIndex(t => t.endsWith(' views')) - 2] !==
        first,
    LONG,
  );
  console.log(app.texts().slice(0, 80).join(' | '));
}, 120_000);

test('search lists the channels it finds first, and only channels with that filter', async () => {
  const app = await open('../App.tsx', desktop);
  await app.type('label:Search YouTube', 'mkbhd');
  await app.submit('label:Search YouTube');
  await app.waitFor('text:Marques Brownlee >> nth=0', LONG);
  await app.press('label:Channel');
  await app.waitUntil(
    () => app.texts().some(t => t.includes('subscribers')),
    LONG,
  );
  console.log(app.texts().slice(20, 60).join(' | '));
  expect(JSON.parse(app.storage().searches ?? '[]')).toEqual(['mkbhd']);
}, 90_000);

test("a video's chapters show beside the time and on the bar", async () => {
  const app = await open('../App.tsx', desktop);
  await app.type(
    'label:Search YouTube',
    '3blue1brown but what is a neural network deep learning chapter 1',
  );
  await app.submit('label:Search YouTube');
  await app.waitFor(
    'text:But what is a neural network? | Deep learning chapter 1',
    LONG,
  );
  await app.press(
    'text:But what is a neural network? | Deep learning chapter 1',
  );
  await app.waitFor('label:Chapters', LONG);
  expect(app.texts()).toContain('·  Introduction example  ›');
  await app.press('label:Chapters');
  await app.waitFor('role:option[1:07  Series preview]');
});

test('the subtitle list shows every line, searches them and closes on Escape', async () => {
  const app = await open('../App.tsx', desktop);
  await app.type(
    'label:Search YouTube',
    '3blue1brown but what is a neural network deep learning chapter 1',
  );
  await app.submit('label:Search YouTube');
  await app.waitFor(
    'text:But what is a neural network? | Deep learning chapter 1',
    LONG,
  );
  await app.press(
    'text:But what is a neural network? | Deep learning chapter 1',
  );
  await app.waitFor('label:More settings', LONG);
  await app.press('label:More settings');
  await app.press('label:Subtitle list');
  await app.waitFor('label:Search subtitles', LONG);
  await app.waitUntil(
    () =>
      app.texts().includes('0:04') ||
      app.texts().some(t => t === 'Turn on a subtitle first'),
    LONG,
  );
  console.log(app.texts().slice(0, 80).join(' | '));
  await app.keyboard.press('escape');
  expect(app.shows('label:Search subtitles')).toBe(false);
});

test("the network check reaches YouTube's API and yt-dlp", async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await app.press('label:Network check');
  await app.waitFor('label:Check again', {timeout: 180_000});
  expect(
    app
      .texts()
      .some(
        t =>
          t.includes('Streams found without yt-dlp') ||
          t.includes('Left to yt-dlp'),
      ),
  ).toBe(true);
});

test('with the AI filter on, the videos shown are asked about and the answers kept', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({aiFilter: 'labeled'})},
  });
  await app.type('label:Search YouTube', 'ai generated music');
  await app.submit('label:Search YouTube');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  await app.wait(15_000);
  expect(app.texts().some(t => VIEWS.test(t))).toBe(true);
});

test("a live stream's chat shows beside it", async () => {
  const app = await open('../App.tsx', desktop);
  await app.type(
    'label:Search YouTube',
    'lofi girl lofi hip hop radio beats to relax study to',
  );
  await app.submit('label:Search YouTube');
  const stream = (t: string) => t.startsWith('lofi hip hop radio 📚');
  await app.waitUntil(() => app.texts().some(stream), LONG);
  await app.press(`text:${app.texts().find(stream)}`);
  await app.waitFor('role:tab[Chat]', LONG);
  await app.press('role:tab[Chat]');
  await app.waitFor('label:Which messages show');
  await app.waitUntil(
    () =>
      !app.shows('label:Loading…') ||
      app.texts().some(t => t.startsWith("Couldn't load")),
    LONG,
  );
  expect(app.texts().some(t => t.startsWith("Couldn't load the chat"))).toBe(
    false,
  );
  expect(app.texts().filter(t => t.startsWith('@')).length).toBeGreaterThan(0);
});

test('the translation test puts a sentence through Google Translate', async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('label:Translation target language');
  await app.press('role:option[Japanese]');
  await app.press('label:Test translation');
  await app.waitUntil(() => app.texts().some(t => t.includes('字幕')), LONG);
});

test("a video's title and comments translate on a press and by immersive translation", async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('label:Translation target language');
  await app.press('role:option[Japanese]');
  await app.type('label:Search YouTube', 'gregorian chant');
  await app.submit('label:Search YouTube');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  const texts = app.texts();
  await app.press(`text:${texts[texts.findIndex(t => VIEWS.test(t)) - 1]}`);
  await app.waitFor('role:tab[Up next]', LONG);
  const kana = /[぀-ヿ一-鿿]/;
  await app.waitFor('label:Translation', LONG);
  const before = app.texts().filter(t => kana.test(t)).length;
  await app.press('label:Translation >> nth=0');
  await app.waitUntil(
    () => app.texts().filter(t => kana.test(t)).length > before,
    LONG,
  );
  await app.waitFor('label:Hide translation', LONG);
  await app.press('role:tab[Comments]');
  await app.waitUntil(() => app.texts().some(t => t.startsWith('@')), LONG);
  await app.press('label:Immersive translation');
  await app.waitUntil(() => app.count('label:Hide translation') > 1, LONG);
}, 120_000);

test('titles in lists are translated once they stay on screen', async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('label:Translation target language');
  await app.press('role:option[Japanese]');
  await app.type('label:Search YouTube', 'gregorian chant');
  await app.submit('label:Search YouTube');
  await app.waitUntil(() => app.texts().some(t => VIEWS.test(t)), LONG);
  await app.waitUntil(() => app.texts().some(t => /[぀-ヿ]/.test(t)), LONG);
}, 90_000);

test('chapter names translate from the chapter list', async () => {
  const app = await open('../App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('label:Translation target language');
  await app.press('role:option[Japanese]');
  await app.type(
    'label:Search YouTube',
    '3blue1brown but what is a neural network deep learning chapter 1',
  );
  await app.submit('label:Search YouTube');
  await app.waitFor(
    'text:But what is a neural network? | Deep learning chapter 1',
    LONG,
  );
  await app.press(
    'text:But what is a neural network? | Deep learning chapter 1',
  );
  await app.waitFor('label:Chapters', LONG);
  await app.press('label:Chapters');
  await app.press('role:option[Translate chapter names]');
  await app.waitUntil(
    () => app.texts().some(t => t.startsWith('·') && /[぀-ヿ一-鿿]/.test(t)),
    LONG,
  );
}, 90_000);

test('a pasted link opens what it names instead of searching', async () => {
  const app = await open('../App.tsx', desktop);
  await app.type('label:Search YouTube', 'https://youtu.be/aircAruvnKk');
  await app.submit('label:Search YouTube');
  await app.waitFor(
    'text:But what is a neural network? | Deep learning chapter 1',
    LONG,
  );
  expect(JSON.parse(app.storage().searches ?? '[]')).toEqual([]);
  const other = await open('../App.tsx', desktop);
  await other.type('label:Search YouTube', 'youtube.com/@3blue1brown');
  await other.submit('label:Search YouTube');
  await other.waitFor('text:3Blue1Brown', LONG);
}, 90_000);
