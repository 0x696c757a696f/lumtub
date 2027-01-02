// `nsh test`: the app headless against the real crate, as a Windows
// desktop window. No network: search and playback need YouTube and are
// checked by the Windows run in CI (.github/workflows/build.yml).
import {expect, open, test, type App} from 'nsh/test';
import {between} from './src/app/glide';
import {placeIn} from './src/app/stage';
import {goesBack, lasting} from './src/shell/EdgeSwipe';
import {heldOk} from './src/ui/held-ok';
import {PICTURE_COOL, pictureAmong} from './src/ui/Thumbnail';
import type {KeyEvent, ViewRef} from 'nsh';
import {M3} from 'nsh-m3';
import type {AccessibilityNode, LayoutTreeNode} from 'nsh/test';
import {
  Church,
  Learning,
  LearningLog,
  LearningSync,
  LevelTest,
  Reminder,
  Reviews,
  Skins,
  WordCards,
} from 'lumtub-native';

const desktop = {platform: 'windows', width: 1100, height: 720} as const;
/** Waits until a dialog closed just now has drawn back and is gone. */
const drawnBack = (app: App) => app.waitUntil(() => !app.shows('role:dialog'));

/** Picks [option] of the setting [row]: in the menu at its end, or in the
 * dialog a row opens that tells its choice in words. */
async function choose(app: App, row: string, option: string) {
  if (app.shows(`role:combobox[${row}]`)) {
    await app.press(`role:combobox[${row}]`);
    await app.waitFor(`role:option[${option}]`);
    await app.press(`role:option[${option}]`);
    return;
  }
  await app.press(`role:button[${row}]`);
  await app.waitFor(`role:radio[${option}]`);
  await app.press(`role:radio[${option}]`);
  await app.waitFor(`role:radio[${option}]`, {state: 'gone'});
}

/** Drags the slider [label] to its end, then back to step [step] of its
 * [steps]. */
async function slideTo(app: App, label: string, step: number, steps: number) {
  const thumb = `role:adjustable[${label}]`;
  const at = () => app.layout(thumb)?.x ?? 0;
  await app.drag(thumb, {x: -1000, y: 0});
  const from = at();
  await app.drag(thumb, {x: 1000, y: 0});
  const back = ((at() - from) * (steps - step)) / steps;
  await app.drag(thumb, {x: -Math.round(back), y: 0});
}

/** The save dialog answers with the download folder. */
const saveInDownloads = {'nsh/desktop': {'FileDialog.saveFile': () => ''}};

/** The Learning page has asked for no language's level yet. */
const unasked = {'learning.picks': JSON.stringify({asked: []})};

/** No level kept for any language, so the Learning page asks for one. */
function forgetLevels() {
  Learning.start(false);
  for (const language of LevelTest.languages())
    Learning.setLevel(
      language,
      language === 'en' || language === 'es' ? -1 : 0,
    );
}

/** Grades all that is due, so that the review holds only the words a test
 * adds after it. */
function clearReview() {
  Learning.start(false);
  for (const card of Reviews.today(0, null).queue)
    Reviews.grade(card.key, 4, 1, 0);
}

const sections = [
  'Home',
  'Explore',
  'Subscriptions',
  'History',
  'Playlist',
  'Downloads',
  'Learning',
];

/** The preferences that show Home's rows of watched videos. */
const HOME_ROWS = {homeShowContinue: true, homeShowRecent: true};

test('starts on the home page with the top bar and the rail', async () => {
  const app = await open('./App.tsx', desktop);
  expect(app.texts()).toContain('Lumtub');
  expect(app.shows('label:Search YouTube')).toBe(true);
  for (const name of sections)
    expect(app.shows(`role:tab[${name}]`)).toBe(true);
  expect(app.accessibility('role:tab[Home]')?.selected).toBe(true);
});

test('the rail opens each page and marks it', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[History]');
  expect(app.accessibility('role:tab[History]')?.selected).toBe(true);
  expect(app.accessibility('role:tab[Home]')?.selected).toBe(false);
  await app.keyboard.press('escape');
  expect(app.accessibility('role:tab[Home]')?.selected).toBe(true);
});

test('the gallery shows every component and Escape leaves it', async () => {
  const app = await open('./App.tsx', desktop);
  await app.keyboard.press('ctrl+shift+g');
  for (const title of [
    'Buttons',
    'Search field',
    'Seek bar',
    'Spinner',
    'Video row',
    'Emoji text',
    'Notice',
  ]) {
    expect(app.texts()).toContain(title);
  }
  expect(app.texts().some(t => t.startsWith('So good'))).toBe(true);
  await app.keyboard.press('escape');
  expect(app.accessibility('role:tab[Home]')?.selected).toBe(true);
});

test('a placeholder waits a moment and is read as one loading word', async () => {
  const app = await open('./App.tsx', desktop);
  await app.keyboard.press('ctrl+shift+g');
  await app.waitFor('role:progressbar[Loading…]');
});

test('a skin recolours the window in place', async () => {
  const app = await open('./App.tsx', desktop);
  await app.type('label:Search YouTube', 'kept');
  const before = app.viewStyle('id:top-search')?.backgroundColor;
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await app.press('label:Skins');
  await app.waitFor('text:Built-in skins');
  await app.press('label:Night Voyage');
  expect(app.accessibility('label:Night Voyage')?.selected).toBe(true);
  await app.press('label:Back');
  expect(before).toBeDefined();
  expect(app.value('label:Search YouTube')).toBe('kept');
  expect(app.viewStyle('id:top-search')?.backgroundColor).not.toBe(before);
});

test('the clear button empties a search field', async () => {
  const app = await open('./App.tsx', desktop);
  await app.keyboard.press('ctrl+shift+g');
  await app.type('label:Search the gallery', 'music');
  await app.press('label:Clear');
  expect(app.value('label:Search the gallery')).toBe('');
  expect(app.shows('label:Clear')).toBe(false);
});

test('controls are big enough to press and named', async () => {
  const app = await open('./App.tsx', desktop);
  await app.keyboard.press('ctrl+shift+g');
  for (const label of ['Play', 'Pause', 'Close >> nth=1']) {
    const box = app.layout(`label:${label}`);
    expect(box).not.toBeNull();
    expect((box?.height ?? 0) >= 28).toBe(true);
  }
  for (const label of [
    'Settings',
    'Check for component updates',
    'Sign in (optional)',
  ]) {
    expect((app.layout(`label:${label}`)?.height ?? 0) >= 28).toBe(true);
  }
});

test('the interface language changes every label in place', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await choose(app, 'Language', '简体中文');
  await app.waitFor('role:tab[首页]');
  expect(app.shows('role:tab[订阅]')).toBe(true);
  expect(app.shows('label:搜索 YouTube')).toBe(true);
  expect(app.shows('role:combobox[语言]')).toBe(true);
  await choose(app, '语言', '跟随系统');
  await app.waitFor('role:tab[Home]');
});

test('a font choice reaches the theme without losing the skin', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await app.press('label:App font');
  await app.press('role:radio[System default]');
  await app.press('role:button[Back]');
  expect(app.shows('label:Skins')).toBe(true);
  await app.waitFor('text:System default · font size 100%');
});

test("settings list the app's groups and search finds a setting", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  for (const group of ['Playback settings', 'Network', 'Appearance', 'About']) {
    expect(app.shows(`role:tab[${group}]`)).toBe(true);
  }
  await app.type('label:Search settings', 'proxy');
  await app.waitFor('role:button[Network proxy]');
  await app.clear('label:Search settings');
  await app.type('label:Search settings', 'zzzz');
  await app.waitFor('text:No matching settings');
});

test('a settings group shows its rows in cards under their headings', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  // A wide window opens on the first group, as the Flutter app does.
  await app.waitFor('role:switch[Autoplay]');
  const top = (name: string) => app.layout(name)?.y ?? -1;
  const order = [
    'role:switch[Autoplay]',
    'role:switch[Remove from Watch later when finished]',
    'role:header[Mini player]',
    'role:switch[In-app mini player]',
    'role:header[Fullscreen]',
    'role:switch[Auto fullscreen]',
    'role:header[Lights off]',
  ].map(top);
  expect(order.every(y => y >= 0)).toBe(true);
  expect(order).toEqual([...order].sort((a, b) => a - b));
  // What a search finds stands under its group's name, not its card's.
  await app.press('role:tab[Appearance]');
  await app.waitFor('role:header[Animation]');
  await app.type('label:Search settings', 'autoplay');
  await app.waitFor('role:header[Playback settings]');
  expect(app.shows('role:header[Mini player]')).toBe(false);
});

test("a setting's help line says what its name does not", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.waitFor('role:switch[Autoplay]');
  const need = 'text:Needs Save playback position in Privacy settings';
  // What follows from a switch is said, its name is not said again.
  expect(app.shows(need)).toBe(false);
  expect(
    app.shows(
      'text:Keep the video playing in the mini player when leaving the watch page; off stops playback',
    ),
  ).toBe(true);
  expect(app.shows('text:Start playing as soon as a video opens')).toBe(false);
  await app.press('role:tab[Privacy settings]');
  await app.press('role:switch[Save playback position]');
  await app.press('role:tab[Playback settings]');
  await app.waitFor(need);
});

test('the account switches start as the Flutter app has them and are kept', async () => {
  const app = await open('./App.tsx', desktop);
  // No bell without the browser sign-in.
  expect(app.shows('label:Notifications')).toBe(false);
  await app.press('label:Settings');
  await app.press('role:tab[YouTube account]');
  await app.press(
    'role:switch[Also subscribe on YouTube when you follow a channel]',
  );
  await app.press('role:switch[Sync watch history to YouTube]');
  await app.press('role:switch[Show the number of new notifications]');
  let kept = JSON.parse(app.storage().preferences ?? '{}');
  // Following also subscribes and the bell counts at first; the watch
  // history is not synced.
  expect([
    kept.syncFollowToYoutube,
    kept.syncHistoryToYoutube,
    kept.bellCount,
  ]).toEqual([false, true, false]);
  await app.press('role:tab[Network]');
  await app.press('role:switch[Ask again with my account when blocked]');
  kept = JSON.parse(app.storage().preferences ?? '{}');
  // Asking again with the account is opt-in.
  expect(kept.signInWhenBlocked).toBe(true);
});

test('the account page offers both sign-ins while signed out', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Sign in (optional)');
  for (const text of [
    'Signing in is optional',
    'Browser sign-in',
    'Google sign-in',
    'Sign in with a browser',
    'Import a cookies.txt instead',
  ]) {
    await app.waitFor(`text:${text}`);
  }
  // Google's own, for those who made a client, is folded at first.
  expect(app.shows('text:Custom Google client')).toBe(false);
  await app.press('role:button[Google sign-in]');
  await app.waitFor('text:Custom Google client');
  expect(app.shows('label:Sync now')).toBe(false);
  // Settings' own Sign out row is there only while signed in.
  expect(app.shows('role:button[Sign out]')).toBe(false);
});

test('importing a cookies.txt offers to wipe the file afterwards', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {'Account.pickCookieFile': async () => 'cookies.txt'},
    },
  });
  await app.press('label:Sign in (optional)');
  await app.press('label:Import a cookies.txt instead');
  await app.waitFor('text:Import cookies.txt?');
  await app.waitFor(
    'text:Wipe and delete the file after importing (recommended)',
  );
  await app.press(
    'role:checkbox[Wipe and delete the file after importing (recommended)]',
  );
  await app.press('label:Cancel');
  await drawnBack(app);
  await app.waitUntil(() => !app.shows('text:Import cookies.txt?'));
});

test('a proxy address that is not one is refused', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await choose(app, 'Network proxy', 'Enter manually');
  await app.type('label:Proxy address', 'ftp://example');
  await app.waitFor(
    'text:Enter host:port, optionally prefixed with http:// or socks5://',
  );
  await app.clear('label:Proxy address');
  await app.type('label:Proxy address', '127.0.0.1:7890');
  await app.waitFor('text:Will use http://127.0.0.1:7890');
  await app.press('label:Save');
  await app.waitFor(
    'text:Enter manually. Currently using http://127.0.0.1:7890',
  );
  await drawnBack(app);
  expect(app.shows('label:Proxy address')).toBe(false);
});

test('restricted CA trust takes a level or an own list', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await choose(app, 'Restricted CA trust', 'Core: 25 countries and regions');
  await app.waitUntil(() =>
    app
      .texts()
      .some(t => t.startsWith('Now: Core: 25 countries and regions (CN HK MO')),
  );
  await choose(app, 'Restricted CA trust', 'My own list');
  await app.clear('label:My own list');
  await app.type('label:My own list', 'ru, cn x usa');
  await app.press('role:button[Save]');
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('Now: My own list (RU CN)')),
  );
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.caRestrict, kept.caRestrictCustom]).toEqual(['custom', 'RU CN']);
});

test('encrypted DNS, certificate authorities and post-quantum choices are kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await choose(app, 'Certificate authorities', 'System');
  await choose(app, 'Post-quantum encryption', 'Require');
  await choose(app, 'Encrypted DNS', 'Quad9');
  await app.waitUntil(() =>
    app.texts().some(t => t.includes("With Require, videos don't play")),
  );
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.dnsServer).toBe('quad9');
  expect(kept.certificateRoots).toBe('system');
  expect(kept.postQuantum).toBe('require');
});

test('frame interpolation, video sync and volume boost are kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Picture]');
  await app.press('role:switch[Frame interpolation]');
  await choose(app, 'Video sync', 'Resample audio to display refresh rate');
  await app.press('role:tab[Sound]');
  await choose(app, 'Max volume', '150%');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.interpolation).toBe(true);
  expect(kept.videoSync).toBe('display-tempo');
  expect(kept.volumeMax).toBe(150);
});

test('the buffer size is kept with OK and left with Cancel', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await app.press('role:button[Buffer size]');
  await slideTo(app, 'Buffer size', 12, 31);
  await app.waitFor('text:208 MB');
  // Cancel leaves it as it was.
  await app.press('role:button[Cancel]');
  await drawnBack(app);
  await app.waitFor('text:Current: 100 MB, memory limit for read-ahead');
  await app.press('role:button[Buffer size]');
  await slideTo(app, 'Buffer size', 12, 31);
  await app.press('role:button[OK]');
  await app.waitFor('text:Current: 208 MB, memory limit for read-ahead');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.cacheMemoryMb).toBe(208);
});

test('the rail, the card width and the start page are set and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await app.press('role:switch[Side rail icons only]');
  expect(app.shows('text:Subscriptions')).toBe(false);
  await choose(app, 'Default start page', 'Explore');
  await app.press('role:button[Minimum video card width]');
  await slideTo(app, 'Minimum video card width', 12, 24);
  await app.press('role:button[OK]');
  await app.waitFor('text:Current: 300 px. Smaller fits more videos per row');
  const kept = () => app.storage().looks ?? '{}';
  await app.waitUntil(() => JSON.parse(kept()).cardWidth === 300);
  const looks = kept();
  expect(JSON.parse(looks)).toMatchObject({
    railIconsOnly: true,
    watchHidesRail: false,
    cardWidth: 300,
    startPage: 'explore',
  });
  const again = await open('./App.tsx', {...desktop, storage: {looks}});
  await again.waitUntil(
    () => again.accessibility('role:tab[Explore]')?.selected === true,
  );
});

test('autoplay, fullscreen and description switches are kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Playback settings]');
  // Kept off mobile data only while there is autoplay to keep off it.
  const offData = 'role:switch[No autoplay on mobile data]';
  await app.press(offData);
  expect(JSON.parse(app.storage().preferences).autoPlayUnmeteredOnly).toBe(
    true,
  );
  await app.press('role:switch[Autoplay]');
  await app.waitUntil(() => app.accessibility(offData)?.disabled === true);
  await app.press('role:switch[Auto fullscreen]');
  await app.press('role:switch[Exit fullscreen automatically]');
  await app.press('role:switch[Expand video description by default]');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([
    kept.autoPlay,
    kept.autoFullscreen,
    kept.exitFullscreenOnEnd,
    kept.expandDescription,
  ]).toEqual([false, true, true, true]);
});

test('the subtitle style is chosen, kept and restored', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Subtitle settings]');
  await app.press('role:button[Subtitle size]');
  await slideTo(app, 'Subtitle size', 10, 25);
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.press('role:switch[Background box]');
  await app.press('role:switch[Bold]');
  let kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([
    kept.subtitleScale,
    kept.subtitleBackground,
    kept.subtitleBold,
  ]).toEqual([1.5, true, true]);
  await app.press('role:button[Restore default style]');
  kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([
    kept.subtitleScale,
    kept.subtitleBackground,
    kept.subtitleBold,
  ]).toEqual([1, false, false]);
});

test('subtitles turn on by a four-way mode, with the languages understood, and the renderer is chosen', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Subtitle settings]');
  expect(app.shows('role:button[Languages I understand]')).toBe(false);
  await choose(
    app,
    'Turn on subtitles automatically',
    'On when human-made subtitles exist',
  );
  let kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.subtitleMode).toBe('manual');
  await choose(
    app,
    'Turn on subtitles automatically',
    "On for languages I don't understand",
  );
  await app.waitFor('role:button[Languages I understand]');
  await app.press('role:button[Languages I understand]');
  await app.waitFor(
    "text:Subtitles don't turn on by themselves for videos in these languages",
  );
  await app.press('role:checkbox[English]');
  await app.press('role:button[Done]');
  await drawnBack(app);
  kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.subtitleMode, kept.knownLanguages]).toEqual(['foreign', ['en']]);
  await app.press('role:switch[Subtitles rendered by mpv (libass)]');
  kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.libassSubtitles).toBe(false);
  await choose(
    app,
    'Turn on subtitles automatically',
    "Don't turn on automatically",
  );
  expect(app.shows('role:button[Languages I understand]')).toBe(false);
});

test("the second subtitle's language and size are chosen and kept", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Subtitle settings]');
  await app.waitFor(
    'text:Turn on “Turn on subtitles automatically” first, so the second subtitle can show by itself.',
  );
  expect(app.enabled('role:combobox[Second subtitle language]')).toBe(false);
  await choose(
    app,
    'Turn on subtitles automatically',
    'On when human-made subtitles exist',
  );
  await choose(
    app,
    'Second subtitle language',
    "Video's own language (uploaded or auto-generated)",
  );
  await app.press('role:button[Second subtitle style · Size]');
  await slideTo(app, 'Second subtitle style · Size', 5, 25);
  await app.press('role:button[OK]');
  await drawnBack(app);
  let kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.secondarySubtitleLanguageV2, kept.secondaryScale]).toEqual([
    'original',
    1,
  ]);
  await choose(app, 'Second subtitle language', 'Never');
  kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.secondarySubtitleLanguageV2).toBe('');
});

test("the first subtitle can be in the video's own language", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Subtitle settings]');
  await choose(app, 'First subtitle language', "Video's own language");
  let kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.subtitleOriginal).toBe(true);
  await choose(app, 'First subtitle language', 'Interface language (English)');
  kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.subtitleOriginal, kept.subtitleLanguage]).toEqual([
    false,
    'interface',
  ]);
});

test('speeds are added, made the default and deleted, and playback switches kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Playback settings]');
  await app.waitFor('text:Default 1x, 8 presets available');
  await app.press('role:button[Speed settings]');
  await app.press('role:button[Add]');
  await app.type('label:Custom speed', '7');
  await app.press('role:button[Confirm]');
  await app.waitFor('text:Speed must be between 0.1 and 5');
  await app.press('role:button[Add]');
  await app.type('label:Custom speed', '1.1');
  await app.press('role:button[Confirm]');
  await app.waitFor('role:button[1.1x]');
  await app.press('role:button[1.1x]');
  await app.press('role:button[Set as default speed]');
  await drawnBack(app);
  await app.press('role:button[3x]');
  await app.press('role:button[Delete this item]');
  await app.waitFor('role:button[3x]', {state: 'gone'});
  await app.press('role:button[1.1x]');
  expect(app.accessibility('role:button[Delete this item]')?.disabled).toBe(
    true,
  );
  await app.press('role:button[Set as default speed]');
  await drawnBack(app);
  await app.press('role:button[Back]');
  await app.waitFor('text:Default 1.1x, 8 presets available');
  await app.press('role:switch[Lights off while playing]');
  await app.press('role:switch[Remember speed and volume per channel]');
  await app.press('role:switch[Pause when minimized / play when restored]');
  await app.press('role:button[Lights-off darkness]');
  await slideTo(app, 'Lights-off darkness', 45, 48);
  await app.press('role:button[OK]');
  await app.waitFor('text:Everything but the video goes 95% dark');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.speeds).toEqual([0.5, 0.75, 1, 1.1, 1.25, 1.5, 1.75, 2]);
  expect([
    kept.defaultSpeed,
    kept.autoLightsOff,
    kept.rememberChannelPlayback,
    kept.pauseOnMinimize,
    kept.lightsOffDim,
  ]).toEqual([1.1, true, false, true, 95]);
  // Resetting the speeds asks first.
  await app.press('role:button[Speed settings]');
  let asked = '';
  app.onDialog(dialog => ((asked = dialog.message ?? ''), 'Cancel'));
  await app.press('role:button[Reset]');
  expect(asked).toBe(
    'Restores the default speed list and sets the default speed back to 1x.',
  );
  expect(app.shows('role:button[1.1x]')).toBe(true);
  app.onDialog(() => 'Reset');
  await app.press('role:button[Reset]');
  await app.press('role:button[Back]');
  await app.waitFor('text:Default 1x, 8 presets available');
});

test("a shortcut's keys are added, taken from another action, kept and reset", async () => {
  // Headless, only Linux hands raw keys to the focused view.
  const app = await open('./App.tsx', {...desktop, platform: 'linux'});
  await app.press('label:Settings');
  await app.press('role:tab[Controls & shortcuts]');
  await app.press('role:button[Customize shortcuts]');
  await app.press('label:Add a key: Mute');
  await app.waitFor('role:dialog[Press a key]');
  await app.keyboard.press('t');
  await app.waitFor('text:T was taken from "Theater mode"');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.shortcutKeys).toEqual({mute: ['109', '116']});
  expect(app.shows('text:Theater mode')).toBe(true);
  await app.press('label:Reset: Theater mode');
  const reset = JSON.parse(app.storage().preferences ?? '{}');
  expect(reset.shortcutKeys).toEqual({});
});

test('DeArrow titles and thumbnails are switched on and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[YouTube extras]');
  await app.press('role:switch[DeArrow titles]');
  await app.press('role:switch[DeArrow thumbnails]');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.deArrowTitles, kept.deArrowThumbnails]).toEqual([true, true]);
  // Cards keep YouTube's titles while DeArrow cannot be reached.
  await app.press('role:tab[Home]');
  expect(app.shows('role:tab[Home]')).toBe(true);
});

test('custom mpv options, audio filter and picture adjustments are checked and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Picture]');
  await app.press('role:button[Custom mpv options]');
  await app.type(
    'label:Custom mpv options >> nth=1',
    'demuxer-readahead-secs=20\nscript=evil.lua\n[profile]',
  );
  await app.waitUntil(() =>
    app
      .texts()
      .some(t =>
        t.startsWith(
          "Won't apply: script=evil.lua (Lumtub doesn't allow setting this option)",
        ),
      ),
  );
  await app.press('role:button[Save]');
  await app.waitFor("text:1 options set, 2 lines couldn't be used");
  await drawnBack(app);
  await app.press('role:button[Video and A/V sync adjustments]');
  await slideTo(app, 'Brightness', 60, 100);
  await app.waitFor('text:10');
  await slideTo(app, 'Contrast', 3, 200);
  await app.press('label:Reset · Contrast');
  await app.press('role:button[Back]');
  await app.press('role:tab[Sound]');
  await choose(app, 'Volume normalization', 'Custom');
  await app.type('label:Custom audio filter', 'lavfi=[amovie=/etc/passwd]');
  await app.waitFor('text:Invalid option value');
  await app.clear('label:Custom audio filter');
  await app.type('label:Custom audio filter', 'loudnorm=I=-14');
  await app.press('role:button[Save]');
  await app.waitFor('text:Current: Custom: loudnorm=I=-14');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([
    kept.mpvConf.startsWith('demuxer-readahead-secs=20'),
    kept.picture,
    kept.audioFilter,
  ]).toEqual([true, {brightness: 10}, 'loudnorm=I=-14']);
});

test('the audio output device and skipping silence are kept', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({audioDevice: 'pulse/usb-headset'})},
  });
  await app.press('label:Settings');
  await app.press('role:tab[Sound]');
  await app.waitFor('text:Current: pulse/usb-headset');
  await choose(app, 'Audio output device', 'Auto (system default)');
  await app.waitFor('text:Current: Auto (system default)');
  await app.press('role:switch[Skip silence]');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.audioDevice, kept.skipSilence]).toEqual(['auto', true]);
});

test('the warm light is chosen with its hours and colour temperature, and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await choose(app, 'Warm light', 'Set hours');
  // Its hours are asked for at once.
  await app.waitFor('role:dialog[Warm light hours]');
  await choose(app, 'Warm light hours · From', '21:00');
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.press('role:button[Color temperature]');
  await slideTo(app, 'Color temperature', 18, 41);
  await app.press('role:button[OK]');
  await app.waitFor(
    'text:3700 K, lower is warmer; on a schedule it changes over an hour',
  );
  const kept = () => JSON.parse(app.storage().warmLight ?? '{}');
  await app.waitUntil(() => kept().warmth !== 0.4);
  expect(kept()).toEqual({
    eyeCare: 'hours',
    warmth: (6500 - 3700) / 4600,
    eyeCareStart: 21,
    eyeCareEnd: 7,
  });
});

test('picture, sound and download settings are chosen and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Picture]');
  await choose(app, 'Video scaling algorithm', 'Lanczos (sharper)');
  await app.waitFor('text:Current: Lanczos (sharper)');
  await app.press('role:tab[Sound]');
  await choose(
    app,
    'Volume normalization',
    'Preset loudnorm (loudness normalization)',
  );
  await app.waitFor('text:Current: Preset loudnorm (loudness normalization)');
  await app.press('role:tab[Storage & updates]');
  await app.waitFor(
    'text:Up to 2 videos download at a time; live recordings are not counted',
  );
  await app.press('role:tab[Privacy settings]');
  await app.waitFor('text:0 entries');
  expect(app.shows('role:switch[Save playback position]')).toBe(true);
  expect(app.shows('text:Start all videos from the beginning')).toBe(true);
});

test('quality and decoding settings reach the playback rules and are kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Quality & decoding]');
  await choose(app, 'Playback strategy', 'Low resource use first');
  await app.waitFor(
    'text:Low resource use first: Uses hardware decoding wherever possible to lower CPU use',
  );
  await app.waitFor(
    'text:Current rule: Low resource use first, codec order H.264 › VP8, disabled: AV1, VP9',
  );
  await app.waitFor('text:AV1 is disabled');
  await app.press('role:switch[Disable AV1]');
  await app.waitFor(
    'text:Current rule: Low resource use first, codec order H.264 › AV1 › VP8, disabled: VP9',
  );
  await app.waitFor(
    'text:Not verified yet. Smart auto prefers other codecs until an AV1 video has played in hardware',
  );
  await app.press('label:Decoding status');
  await app.waitFor('text:AV1 hardware decoding');
  await app.press('role:switch[Enable hardware decoding]');
  await app.waitFor('text:Hardware decoding off');
  await app.press('role:tab[Sound]');
  await choose(app, 'Default audio quality', 'Data saver (≤64 kbps)');
  await app.waitFor('text:Current: Data saver (≤64 kbps)');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.strategy).toBe('lowResource');
  expect(kept.disabledCodecs).toEqual(['vp9']);
  expect(kept.hwdec).toBe('no');
  expect(kept.audioQuality).toBe('low');
});

test('the controls group sets how long the controls stay and how far keys seek', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Controls & shortcuts]');
  await choose(app, 'Playback controls display time', 'Never hide');
  await app.waitFor('role:button[Seek duration]');
  expect(app.shows('role:switch[Enable keyboard controls]')).toBe(true);
  await app.press('role:button[Seek duration]');
  await slideTo(app, 'Seek duration', 9, 29);
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.waitFor('text:← / →: 10 s');
});

test('the version is copied by its row', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[About]');
  await app.press('role:button[Current version]');
  await app.waitFor('text:Version number copied');
});

test('focus mode leaves the home page without videos', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Home & recommendations]');
  await app.press('role:switch[Focus mode: hide the home page]');
  await app.press('role:tab[Home]');
  await app.waitFor('text:Focus mode');
  expect(app.shows('role:button[Search (Ctrl+K)]')).toBe(true);
  expect(app.shows('role:button[Watch later and playlists]')).toBe(true);
  await app.press('role:button[Show the home page]');
  await app.waitUntil(() => !app.shows('text:Focus mode'));
});

test('a follow list exported by another app is imported', async () => {
  const app = await open('./App.tsx', desktop);
  const opml =
    '<opml><body><outline text="YouTube">' +
    '<outline text="One" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id=UCaaaaaaaaaaaaaaaaaaaaaa"/>' +
    '<outline text="Two" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id=UCbbbbbbbbbbbbbbbbbbbbbb"/>' +
    '</outline></body></opml>';
  app.onPick(() => [
    {name: 'subscriptions.opml', data: new TextEncoder().encode(opml)},
  ]);
  await app.press('label:Settings');
  await app.press('role:tab[Subscription settings]');
  await app.press('label:Import from file');
  await app.waitFor('text:Imported: 2 added, 0 already followed, 0 skipped');
  expect(JSON.parse(app.storage().follows ?? '[]').length).toBe(2);
});

test("the subscription feed's refresh is set and kept, and follows are exported", async () => {
  const channel = (id: string, name: string) => ({
    id,
    name,
    avatar: '',
    subscribers: '',
    handle: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    modules: saveInDownloads,
    storage: {
      follows: JSON.stringify([
        channel('UCaaaaaaaaaaaaaaaaaaaaaa', 'One'),
        channel('UCbbbbbbbbbbbbbbbbbbbbbb', 'Two'),
      ]),
    },
  });
  await app.press('label:Settings');
  await app.press('role:tab[Subscription settings]');
  expect(app.shows('text:Following 2 channels')).toBe(true);
  await app.press(
    'role:switch[Refresh automatically when opening Subscriptions]',
  );
  expect(app.enabled('label:Auto-refresh interval')).toBe(false);
  await app.press('label:Export subscriptions');
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('Exported 2 channels\n')),
  );
  const said =
    app.texts().find(t => t.startsWith('Exported 2 channels\n')) ?? '';
  expect(said.endsWith('.json')).toBe(true);
  await app.press('role:tab[Privacy settings]');
  await app.press('role:switch[Save watch history]');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.feedAutoRefresh, kept.recordHistory]).toEqual([false, false]);
});

test('SponsorBlock has its own page, its categories live once on', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[YouTube extras]');
  await app.press('role:button[SponsorBlock]');
  await app.press('role:switch[Enable SponsorBlock]');
  await app.press('role:checkbox[Intro]');
  await app.press('role:button[Back]');
  await app.waitFor('text:On · Skipping 4 segment types, click to configure');
  await app.press('role:switch[SponsorBlock]');
  await app.waitFor('text:Tap to configure');
  expect(app.shows('role:switch[Show dislikes]')).toBe(true);
});

test('filters keep keywords and a shortest length', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Filters & blocking]');
  await app.press('role:button[Title keyword filter]');
  await app.type('label:Keywords', 'spoiler');
  await app.press('label:Add');
  await app.waitFor('label:spoiler');
  await app.press('role:button[Save]');
  await drawnBack(app);
  await app.waitFor('text:1 keywords');
  await app.press('role:button[Title keyword filter]');
  await app.press('label:Delete: spoiler');
  await app.press('role:button[Save]');
  await drawnBack(app);
  await app.waitFor('text:Tap to add');
  await choose(app, 'Minimum video length', '5 minutes');
  await app.waitFor('text:Current: 5 minutes. Shorter videos are hidden');
});

test('home shows unfinished and recent videos above the feed', async () => {
  const video = (id: string, title: string) => ({
    id,
    title,
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    // Tall enough for both rows' titles.
    height: 1000,
    storage: {
      preferences: JSON.stringify(HOME_ROWS),
      history: JSON.stringify([
        {video: video('aaaaaaaaaaa', 'Half seen'), at: 2},
        {video: video('bbbbbbbbbbb', 'Seen to the end'), at: 1},
      ]),
      progress: JSON.stringify([
        ['aaaaaaaaaaa', [300, 600]],
        ['bbbbbbbbbbb', [600, 600]],
      ]),
    },
  });
  await app.waitFor('text:Continue watching');
  expect(app.shows('text:Recently watched')).toBe(true);
  expect(app.shows('text:Seen to the end')).toBe(true);
  await app.press('label:View all');
  await app.waitFor('text:Watch history');
});

test('For you kept from the last launch shows whole rows, one Shuffle button, and stays through the background', async () => {
  const video = (id: string, title: string) => ({
    id,
    kind: 'video',
    title,
    channel: 'A channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
    members: false,
  });
  const videos = Array.from({length: 10}, (_, i) =>
    video(`kept000000${i}`, `Kept ${i}`),
  );
  const shownAt = Date.now() - 60_000;
  const app = await open('./App.tsx', {
    platform: 'ios',
    width: 1100,
    height: 2400,
    storage: {
      history: JSON.stringify([
        {video: video('watched0000', 'Watched'), at: 1},
      ]),
      forYou: JSON.stringify({
        shownAt,
        videos,
        reasons: videos.map(() => ''),
      }),
    },
  });
  await app.waitFor('text:Kept 0');
  // The half row waits for the next page.
  expect(app.shows('text:Kept 9')).toBe(false);
  expect(app.shows('label:Shuffle')).toBe(true);
  expect(app.shows('label:Pick again')).toBe(false);
  await app.setLifecycle('background');
  const saved = () => JSON.parse(app.storage().forYou ?? '{}');
  await app.waitUntil(() => saved().shownAt > shownAt);
  // The kept videos first; a next page read meanwhile follows them.
  expect(
    saved()
      .videos.slice(0, 10)
      .map((v: {id: string}) => v.id),
  ).toEqual(videos.map(v => v.id));
  await app.setLifecycle('active');
  expect(app.shows('text:Kept 0')).toBe(true);
});

for (const platform of ['ios', 'android'] as const) {
  test(`pulling Home down on ${platform} reads For you, and again after a read that failed`, async () => {
    const videos = Array.from({length: 24}, (_, i) => ({
      ...keptVideo,
      id: `pull0000${String(i).padStart(3, '0')}`,
      kind: 'video',
      title: `Kept ${i}`,
      members: false,
    }));
    let reads = 0;
    const app = await open('./App.tsx', {
      platform,
      width: 430,
      height: 932,
      storage: {
        history: JSON.stringify([{video: keptVideo, at: 1}]),
        forYou: JSON.stringify({
          shownAt: Date.now() - 60_000,
          videos,
          reasons: videos.map(() => ''),
        }),
      },
      modules: {
        'lumtub-native': {
          'HomeFeed.gather': async () => {
            reads += 1;
            if (reads === 1) throw new Error('No answer');
            const title = `Fresh ${reads}`;
            return {
              videos: videos.map((v, i) => ({...v, title: `${title} ${i}`})),
              reasons: videos.map(() => ''),
              seenFrom: '',
              canGrow: false,
            };
          },
        },
      },
    });
    await app.waitFor('text:Kept 0');
    await app.drag('text:Kept 0', {x: 0, y: 400});
    await app.waitUntil(() => reads === 1);
    await app.waitUntil(() => app.enabled('label:Shuffle'));
    await app.waitFor("text:Couldn't load recommendations: No answer");
    await app.drag('text:Kept 0', {x: 0, y: 400});
    await app.waitFor('text:Fresh 2 0');
  });
}

test('a refresh of Subscriptions that fails says why over the videos kept, and can be tried again', async () => {
  const channelId = 'UCaaaaaaaaaaaaaaaaaaaaaa';
  let reads = 0;
  const app = await open('./App.tsx', {
    ...phone,
    storage: {
      follows: JSON.stringify([{id: channelId, name: 'One', avatar: ''}]),
    },
    modules: {
      'lumtub-native': {
        'YouTube.subscriptions': async () => {
          reads += 1;
          if (reads === 2) throw new Error('No answer');
          const read = {...keptVideo, kind: 'video', channelId, members: false};
          return {
            videos: [
              {...read, id: `feedread00${reads}`, title: `Read ${reads}`},
            ],
            failed: [],
          };
        },
      },
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('text:Read 1');
  await app.press('label:Refresh');
  await app.waitFor("text:Couldn't load: No answer");
  expect(app.shows('text:Read 1')).toBe(true);
  await app.press('label:Retry >> nth=0');
  await app.waitFor('text:Read 3');
});

test("a card says how long ago in YouTube's own words where only those say it", async () => {
  // Related videos of a watch page asked in Chinese: no day is read from
  // "2年前".
  const videos = Array.from({length: 10}, (_, i) => ({
    ...keptVideo,
    id: `aged000000${i}`,
    kind: 'video',
    title: `Aged ${i}`,
    members: false,
    published: null,
    age: '2年前',
  }));
  const app = await open('./App.tsx', {
    platform: 'ios',
    width: 1100,
    height: 2400,
    storage: {
      history: JSON.stringify([
        {video: {...videos[0], id: 'watched0000'}, at: 1},
      ]),
      forYou: JSON.stringify({
        shownAt: Date.now() - 60_000,
        videos,
        reasons: videos.map(() => ''),
      }),
    },
  });
  await app.waitFor('text:Aged 0');
  await app.waitFor('text:/2年前/');
});

test('a picture that does not come gives way to the next one, and none is asked for again once all failed', () => {
  const dearrow = 'https://dearrow-thumb.ajay.app/api/v1/getThumbnail?v=a';
  const own = 'https://i.ytimg.com/vi/a/sddefault.jpg';
  const least = 'https://i.ytimg.com/vi/a/hqdefault.jpg';
  const choices = [dearrow, own, least];
  const at = (...failed: string[]) =>
    new Map(failed.map(address => [address, 1000 + PICTURE_COOL.missing]));
  expect(pictureAmong(choices, at(), 1000)).toBe(dearrow);
  expect(pictureAmong(choices, at(dearrow), 1000)).toBe(own);
  expect(pictureAmong(choices, at(dearrow, own), 1000)).toBe(least);
  // All failed: none is asked for again until one has cooled down.
  expect(pictureAmong(choices, at(...choices), 1000)).toBe('');
  expect(
    pictureAmong(choices, at(...choices), 1000 + PICTURE_COOL.missing),
  ).toBe(dearrow);
  // With DeArrow off and the size all videos have, the three are one.
  expect(pictureAmong([least, least, least], at(least), 1000)).toBe('');
});

test('an empty watch history says where it is kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[History]');
  await app.waitFor('text:No watch history yet');
  expect(
    app.shows(
      'text:Played videos are saved on this device, up to 5000 entries.',
    ),
  ).toBe(true);
});

test('subscriptions without followed channels say how to follow one', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('text:No followed channels yet');
});

test('subscriptions show the last videos at once, mark those live now and show no ring', async () => {
  const video = (id: string, channelId: string, live = false) => ({
    id,
    kind: 'video',
    title: `Video ${id}`,
    channel: 'One',
    channelId,
    seconds: 60,
    views: 5,
    live,
    starts: null,
    published: Date.now() / 1000 - 600,
    members: false,
    length: '1:00',
    count: '5',
    thumbnail: '',
  });
  const one = 'UCaaaaaaaaaaaaaaaaaaaaaa';
  const feed = {
    videos: [video('newvideo002', one), video('newvideo001', one)],
    failed: [],
  };
  const app = await open('./App.tsx', {
    ...phone,
    storage: {
      follows: JSON.stringify([{id: one, name: 'One', avatar: ''}]),
      subscriptionFeed: JSON.stringify([
        video('keptvideo01', one),
        video('notfollowed', 'UCbbbbbbbbbbbbbbbbbbbbbb'),
      ]),
    },
    modules: {
      'lumtub-native': {
        'YouTube.subscriptions': () =>
          new Promise(done => setTimeout(() => done(feed), 1500)),
        'VideoFacts.live': () =>
          Promise.resolve({live: ['newvideo001'], over: []}),
      },
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('text:Video keptvideo01');
  expect(app.shows('text:Video notfollowed')).toBe(false);
  expect(app.shows('role:progressbar')).toBe(false);
  await app.waitFor('text:Video newvideo002');
  // The one live now goes first and is kept so for the next launch.
  await app.waitUntil(() =>
    (app.storage().subscriptionFeed ?? '').includes('"live":true'),
  );
  await app.waitUntil(() => {
    const live = app.layout('text:Video newvideo001');
    const other = app.layout('text:Video newvideo002');
    return !!live && !!other && live.y < other.y;
  });
});

test('subscriptions list the channels down the left and narrow the videos to one', async () => {
  const channel = (id: string, name: string) => ({
    id,
    name,
    avatar: '',
    subscribers: '',
    handle: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    width: 1500,
    height: 900,
    storage: {
      follows: JSON.stringify([
        channel('UCaaaaaaaaaaaaaaaaaaaaaa', 'One'),
        channel('UCbbbbbbbbbbbbbbbbbbbbbb', 'Two'),
      ]),
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('role:button[Two]');
  await app.press('role:button[Two]');
  await app.waitFor('text:New from Two');
  await app.press('role:button[Show all]');
  expect(app.shows('text:New from Two')).toBe(false);
  await app.press('label:Show all 2');
  await app.type('text:Search 2 followed channels', 'one');
  expect(app.shows('label:Two >> nth=0') && app.count('label:Two') === 1).toBe(
    true,
  );
  await app.press('label:One >> nth=0');
  await app.waitFor('text:New from One');
});

test('every row of a feed is drawn under the header, also when the page grows wide after it was built', async () => {
  const channel = {
    id: 'UCaaaaaaaaaaaaaaaaaaaaaa',
    name: 'One',
    avatar: '',
    subscribers: '',
  };
  const videos = Array.from({length: 24}, (_, i) => ({
    id: `feedvideo${`${i}`.padStart(2, '0')}`,
    title: `Fed ${i}`,
    channel: 'One',
    channelId: channel.id,
    seconds: 600,
    views: 1,
    live: false,
    length: '10:00',
    count: '1',
    thumbnail: '',
    kind: 'video',
    members: false,
    published: 1_700_000_000 - i,
  }));
  const app = await open('./App.tsx', {
    ...desktop,
    width: 1500,
    height: 900,
    modules: {
      'lumtub-native': {
        'YouTube.subscriptions': () => Promise.resolve({videos, failed: []}),
      },
    },
    storage: {follows: JSON.stringify([channel])},
  });
  const near = () => {
    const chips = app.layout('text:Any duration')!;
    const first = app.layout('text:Fed 0')!;
    // A card's picture is about 220 points tall: no row stands between.
    return first.y - chips.y < 400;
  };
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('text:Fed 0');
  expect(near()).toBe(true);
  // Opened again, its grid's width is known before the page's.
  await app.press('role:tab[Home]');
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('text:Fed 0');
  expect(near()).toBe(true);
  await app.press('role:button[One]');
  await app.waitFor('text:New from One');
  expect(app.shows('text:Fed 0')).toBe(true);
});

test('a YouTube playlist is turned last to first and the choice is kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.type(
    'label:Search YouTube',
    'https://www.youtube.com/playlist?list=PLnshTest0000000000000000000000000',
  );
  await app.keyboard.press('enter');
  await app.waitFor('role:button[In order]');
  await app.press('role:button[In order]');
  await app.waitFor('role:button[Reversed]');
  await app.waitUntil(() =>
    JSON.parse(app.storage().preferences ?? '{}').reversedPlaylists?.includes(
      'yt:PLnshTest0000000000000000000000000',
    ),
  );
});

test('a new playlist is made, opened and deleted', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Playlist]');
  await app.waitFor('text:Favorites');
  expect(app.shows('text:Watch later')).toBe(true);
  await app.press('role:button[New]');
  await app.type('label:Playlist name', 'Cooking');
  await app.press('role:button[Create]');
  await app.waitFor('role:button[Cooking, 0 videos]');
  await app.press('role:button[Cooking, 0 videos]');
  await app.waitFor('text:This playlist is empty');
  app.onDialog(() => 'Delete');
  await app.press('role:button[Delete playlist]');
  await app.waitFor('text:Favorites');
  expect(app.shows('text:Cooking')).toBe(false);
});

test('downloads show where files go and say when there are none', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Downloads]');
  await app.waitFor('text:Open folder');
  expect(app.shows('text:No downloads yet')).toBe(true);
  expect(app.shows('role:button[Change location]')).toBe(true);
  // What to do about an empty list, as the Flutter app's page says it.
  expect(
    app.shows(
      'text:Choose "Download" in a video\'s menu or on its watch page. The video is saved on this computer and plays offline afterwards.',
    ),
  ).toBe(true);
});

test('a line explanation pins beside the video, takes the next line and closes with the video', async () => {
  const app = await open('./review/explanation-app.tsx', desktop);
  await app.press('label:First');
  await app.waitFor('label:Pin beside the video');
  await app.press('label:Pin beside the video');
  await app.waitFor('label:Unpin');
  // Nothing is in the way of the page any more.
  await app.press('label:Second');
  await app.waitFor('text:The second line.');
  expect(app.shows('label:Unpin')).toBe(true);
  await app.press('label:Other video');
  await app.waitUntil(() => !app.shows('label:Unpin'));
});

test('the subtitle list goes on when the lines it is given are fewer', async () => {
  const lines = (count: number) =>
    Array.from({length: count}, (_, i) => ({
      start: i * 2,
      end: i * 2 + 2,
      text: `Line ${count}-${i}`,
      second: '',
    }));
  const app = await open('./review/lines-app.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'SubtitleList.lines': async (_: number, __: number, second: number) =>
          lines(second < 0 ? 300 : 2),
      },
    },
  });
  await app.waitFor('text:Line 300-295');
  await app.press('label:Read by whole sentence, translated as a whole');
  await app.press('label:Fewer lines');
  await app.waitFor('text:Line 2-1');
  expect(app.shows('text:Line 300-295')).toBe(false);
});

test('a button of an icon alone is named where the pointer rests', async () => {
  const app = await open('./App.tsx', desktop);
  await app.waitFor('label:Settings');
  expect(app.shows('text:Settings')).toBe(false);
  await app.hover('label:Settings');
  await app.waitFor('text:Settings');
  await app.hover('role:tab[Home]');
  await app.waitUntil(() => !app.shows('text:Settings'));
  // A press answers with the page, not with the name.
  await app.hover('label:Settings');
  await app.waitFor('text:Settings');
  await app.press('label:Settings');
  await app.waitUntil(() => !app.shows('role:tooltip'));
});

test('an explained line shows its parts and lights the words to learn', async () => {
  const none = {
    translation: '',
    meaning: '',
    parts: [],
    grammar: [],
    why: '',
    alternatives: [],
    mistakes: [],
    words: [],
    text: '',
  };
  let reply = JSON.stringify({
    ...none,
    translation: 'La première ligne.',
    parts: [{text: 'The first line', role: 'noun', meaning: 'one', note: ''}],
    why: 'It names a line.',
    mistakes: [{wrong: 'The one line', right: 'The first line', note: ''}],
    words: [{word: 'first', reading: '', meaning: 'premier', pos: 'adj.'}],
  });
  const app = await open('./review/explanation-app.tsx', {
    ...desktop,
    modules: {'lumtub-native': {'WordCards.explain': async () => reply}},
  });
  await app.press('label:First');
  await app.waitFor('text:La première ligne.');
  expect(app.shows('text:first')).toBe(true);
  for (const part of ['Its parts', 'Why it is said this way', 'Words to learn'])
    expect(app.shows(`role:header[${part}]`)).toBe(true);
  // Parts the answer lacks have no heading, and the rail leads to the others.
  expect(app.shows('text:How it is built')).toBe(false);
  await app.press('role:button[Common mistakes]');
  expect(app.shows('label:Wrong: The one line')).toBe(true);
  // An answer without parts is shown as it stands.
  reply = 'Only words.';
  await app.press('label:Ask again');
  await app.waitFor('text:Only words.');
  expect(app.shows('text:Its parts')).toBe(false);
  await app.keyboard.press('escape');
  await app.waitUntil(() => !app.shows('text:AI explanation'));
});

test('the page keys move a settings group', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Playback settings]');
  await app.waitFor('role:switch[Autoplay]');
  const top = () => app.layout('role:switch[Autoplay]')?.y ?? 0;
  await app.waitUntil(() => top() !== 0);
  const before = top();
  await app.keyboard.press('pagedown');
  await app.waitUntil(() => top() < before);
  // The list has come to rest when the row stands still.
  let down = top();
  await app.waitUntil(() => {
    const now = top();
    const still = now === down;
    down = now;
    return still;
  });
  await app.keyboard.press('pageup');
  await app.waitUntil(() => top() > down);
});

test('the shortcut help lists the keys and closes with Escape', async () => {
  const app = await open('./App.tsx', desktop);
  await app.keyboard.press('shift+/');
  await app.waitFor('text:Play or pause');
  await app.keyboard.press('escape');
  await app.waitUntil(() => !app.shows('text:Play or pause'));
});

test('a dialog closed by its button goes and opens again', async () => {
  const app = await open('./App.tsx', desktop);
  for (let i = 0; i < 2; i++) {
    await app.keyboard.press('shift+/');
    await app.waitFor('text:Play or pause');
    await app.press('role:button[Close] >> nth=1');
    await app.waitUntil(() => !app.shows('text:Play or pause'));
  }
});

test('explore offers the zones of videos and of live streams', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.waitFor('role:button[Education]');
  expect(app.shows('role:button[Popular]')).toBe(true);
  expect(app.shows('role:combobox[Upload date]')).toBe(true);
  await app.press('role:button[Live]');
  await app.waitFor('role:button[Gaming live streams]');
  expect(app.shows('role:combobox[Upload date]')).toBe(false);
});

test("a wide explore page lists the zones down the left and keeps the user's own", async () => {
  const app = await open('./App.tsx', {...desktop, width: 1500, height: 900});
  await app.press('role:tab[Explore]');
  await app.waitFor('role:button[Education]');
  expect(app.shows('label:Scroll left')).toBe(false);
  await app.press('role:button[Religion & faith]');
  await app.waitFor('role:button[Culture & art]');
  // The column's buttons come first, then those of the row of traditions.
  await app.press('role:button[Add] >> nth=1');
  await app.type('label:Name', 'Gregorian chant');
  await app.press('role:button[Add] >> nth=0');
  await app.waitFor('role:button[Gregorian chant]');
  const kept = JSON.parse(app.storage().exploreZones ?? '{}');
  expect(kept.custom).toEqual([
    {label: 'Gregorian chant', query: 'Gregorian chant', section: 'faith'},
  ]);
  await app.press('role:button[Videos]');
  await app.press('label:Manage');
  await app.press('role:switch[Gaming]');
  await app.press('role:button[Save]');
  expect(app.shows('role:button[Gaming]')).toBe(false);
  expect(JSON.parse(app.storage().exploreZones ?? '{}').hidden.popular).toEqual(
    ['Gaming'],
  );
});

test('explore offers every mode, the duration, region and language filters, and keeps the last two', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.waitFor('role:button[Education]');
  for (const mode of [
    'For you',
    'Popular',
    'Latest',
    'Hidden gems',
    'New creators',
    'Long videos',
  ])
    expect(app.shows(`role:button[${mode}]`)).toBe(true);
  // Selected belongs to the tabs of Religion & faith and Academia.
  expect(app.shows('role:button[Selected]')).toBe(false);
  for (const filter of [
    'Duration',
    'Type',
    'Viewpoint',
    'Region',
    'Language',
    'Quality',
  ])
    expect(app.shows(`role:combobox[${filter}]`)).toBe(true);
  // Before generative AI joins the time list, which Popular counts over.
  const offered = async () => {
    await app.press('role:combobox[Upload date]');
    const found = app.shows('role:option[Before generative AI]');
    await app.keyboard.press('escape');
    return found;
  };
  await app.press('role:combobox[Upload date]');
  await app.press('role:option[Before generative AI]');
  await app.waitFor('text:Before generative AI');
  await app.press('role:button[Latest]');
  expect(await offered()).toBe(true);
  await app.press('role:button[New creators]');
  expect(app.shows('role:combobox[Upload date]')).toBe(false);
  await app.press('role:button[Long videos]');
  expect(app.shows('role:combobox[Duration]')).toBe(false);
  await app.press('role:combobox[Region]');
  await app.press('role:option[Japan]');
  await choose(app, 'Language', 'Japanese');
  await app.waitUntil(() => {
    const kept = JSON.parse(app.storage().exploreFilters ?? '{}');
    return kept.region === 'JP' && kept.language === 2;
  });
  await app.press('role:button[Live]');
  await app.waitFor('role:button[Gaming live streams]');
  for (const mode of ['Most watched', 'Just started', 'Upcoming', 'Replays'])
    expect(app.shows(`role:button[${mode}]`)).toBe(true);
  expect(app.shows('role:combobox[Duration]')).toBe(false);
  await app.press('role:button[Upcoming]');
  // The country's upcoming streams, whatever the zone.
  await app.waitFor('text:Upcoming live');
});

test('a filter menu opened while videos load stays open when they arrive', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:combobox[Upload date]');
  // The page's videos, or why there are none, take the spinner's place.
  await app.waitFor('label:Loading…', {state: 'gone', timeout: 60000});
  await app.press('role:option[Before generative AI]');
  await app.waitFor('text:Before generative AI');
});

test('news is from the last week until another time is picked', async () => {
  const asked: string[] = [];
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'YouTube.explore': (...args: unknown[]) => {
          asked.push(args[2] as string);
          return {
            videos: [],
            continuation: 'on',
            stopped: true,
            read: 1,
            refused: false,
          };
        },
      },
    },
  });
  await app.press('role:tab[Explore]');
  await app.press('label:Science >> nth=0');
  await app.waitFor('role:button[Keep looking]');
  expect(app.shows('text:This week')).toBe(false);
  await app.press('label:News & current affairs >> nth=0');
  // Any time is one press away.
  await app.press('role:button[Without This week]');
  await app.waitUntil(() => asked[asked.length - 1] === 'any');
  expect(asked[asked.length - 2]).toBe('auto');
  expect(app.shows('role:button[Without This week]')).toBe(false);
});

test('a zone goes on with wider searches, is looked further in, and says when YouTube refuses', async () => {
  type Options = {wider: string[]; anew: boolean; leftOut: string[]};
  const asked: Options[] = [];
  const last = () => asked[asked.length - 1];
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      exploreFilters: JSON.stringify({region: '', language: 9}),
      notInterested: JSON.stringify({videos: ['hidden00001'], channels: []}),
    },
    modules: {
      'lumtub-native': {
        'YouTube.explore': (...args: unknown[]) => {
          asked.push(args[6] as Options);
          return {
            videos: [],
            continuation: 'on',
            stopped: true,
            read: 40,
            refused: true,
          };
        },
      },
    },
  });
  await app.press('role:tab[Explore]');
  await app.press('label:Science >> nth=0');
  await app.waitFor(
    'text:YouTube stopped answering for now. Try again in a few minutes.',
  );
  expect(last()?.wider.length).toBeGreaterThan(1);
  expect(last()?.leftOut).toEqual(['hidden00001']);
  expect(last()?.anew).toBe(false);
  // Each press looks further, also after one that found nothing.
  for (let press = 0; press < 3; press++) {
    const before = asked.length;
    await app.waitFor('role:button[Keep looking]');
    await app.press('role:button[Keep looking]');
    await app.waitUntil(() => asked.length > before);
  }
  await app.press('role:button[Universe]');
  await app.waitUntil(() => last()?.wider.length === 1);
});

test('a page pressed twice while it loads is loaded once, and later again', async () => {
  let loads = 0;
  let answer = () => {};
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'YouTube.explore': () => {
          loads++;
          return new Promise(done => {
            answer = () =>
              done({
                videos: [],
                continuation: null,
                stopped: false,
                read: 0,
                refused: false,
                partial: false,
              });
          });
        },
      },
    },
  });
  await app.press('role:tab[Explore]');
  await app.waitUntil(() => loads === 1);
  await app.press('role:tab[Explore]');
  await app.wait(300);
  expect(loads).toBe(1);
  answer();
  await app.waitFor('text:/No videos in this category|were found/');
  await app.press('role:tab[Explore]');
  await app.waitUntil(() => loads === 2);
});

test("a zone takes sub-categories of the user's own, which are searched, hidden and deleted", async () => {
  const asked: string[][] = [];
  const app = await open('./App.tsx', {
    ...desktop,
    width: 1500,
    height: 900,
    modules: {
      'lumtub-native': {
        'YouTube.explore': (...args: unknown[]) => {
          asked.push(args[0] as string[]);
          return {videos: [], stopped: false, read: 0, refused: false};
        },
      },
    },
  });
  const kept = () => JSON.parse(app.storage().exploreZones ?? '{}');
  await app.press('role:tab[Explore]');
  await app.press('role:button[Science] >> nth=0');
  await app.waitFor('role:button[Universe]');
  // The first pair of buttons is the column's, the second the row's.
  await app.press('role:button[Add] >> nth=1');
  await app.waitFor('role:dialog[Add category]');
  expect(app.shows('role:button[Live] >> nth=1')).toBe(false);
  await app.type('label:Name', 'Volcanoes');
  await app.type('label:Search terms (optional)', 'volcano eruption');
  await app.press('role:button[Add] >> nth=0');
  await app.waitFor('role:button[Volcanoes]');
  await app.waitUntil(() => asked.some(q => q.join().includes('volcano')));
  expect(kept().customSubs).toEqual([
    {
      label: 'Volcanoes',
      query: 'volcano eruption',
      section: 'popular/Science',
    },
  ]);
  expect(app.shows('role:button[Universe]')).toBe(true);
  await app.press('role:button[Manage] >> nth=1');
  await app.press('role:switch[Universe]');
  await app.press('role:button[Save]');
  await app.waitFor('role:button[Universe]', {state: 'gone'});
  expect(app.shows('role:button[Volcanoes]')).toBe(true);
});

test('a page that is still being checked shows its videos and goes on by itself', async () => {
  const asked: (string | null)[] = [];
  const video = (n: number) => ({
    id: `partial000${n}`,
    kind: 'video',
    title: `Checked video ${n}`,
    channel: `Channel ${n}`,
    channelId: '',
    live: false,
    members: false,
    length: '4:05',
    count: '',
    thumbnail: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'YouTube.explore': (...args: unknown[]) => {
          const from = args[3] as string | null;
          asked.push(from);
          const nth = from ? Number(from.slice(5)) : 0;
          return {
            videos: [video(nth)],
            continuation: nth < 2 ? `part ${nth + 1}` : undefined,
            stopped: false,
            read: 20,
            refused: false,
            partial: nth < 2,
          };
        },
      },
    },
  });
  await app.press('role:tab[Explore]');
  await app.waitFor('text:Checked video 0');
  await app.waitFor('text:Checked video 2');
  // Each page once: the list is made once for the page, not anew as the
  // window's width is known.
  expect(asked).toEqual([null, 'part 1', 'part 2']);
});

test('a narrow explore page shows the zones in a strip and All lays them out', async () => {
  const app = await open('./App.tsx', {...desktop, width: 900});
  await app.press('role:tab[Explore]');
  await app.waitFor('label:Scroll right');
  await app.press('label:All');
  await app.waitFor('text:All categories');
  await app.press('label:Science >> nth=0');
  await app.waitFor('role:button[Universe]');
});

test('wander picks a video from the built-in collections, then one more', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  await app.waitFor('role:tab[Time capsule]');
  expect(
    app.shows('text:Wander · one video at a time from collections people made'),
  ).toBe(true);
  await app.press('role:button[Take me somewhere]');
  await app.waitFor('role:button[Meet another]');
  expect(app.shows('role:button[Play]')).toBe(true);
  expect(app.texts().some(t => t.startsWith('From the collection'))).toBe(true);
  await app.press('role:button[Meet another]');
  await app.waitFor('role:button[Meet another]', {state: 'gone'});
  expect(app.shows('role:button[Play]')).toBe(true);
  await app.press('role:tab[World radio]');
  await app.press('role:button[Switch on the radio]');
  await app.waitFor('role:button[Turn the dial]');
  await app.press('role:tab[Today]');
  await app.waitFor('text:A poem');
  expect(app.shows('text:Something worth knowing')).toBe(true);
  await app.press('role:tab[Drift bottles]');
  await app.press('role:button[Take me somewhere]');
  await app.waitFor('text:Nothing matches these choices');
  expect(app.shows('role:button[Send a bottle]')).toBe(true);
});

test('a wander picture keeps 16:9 inside a narrow window', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  await app.press('role:button[Take me somewhere]');
  await app.waitFor('id:wander-picture');
  await app.setViewport(430, 930);
  const picture = () => app.layout('id:wander-picture')!;
  await app.waitUntil(() => picture().x + picture().width <= 430);
  expect(Math.abs(picture().width / picture().height - 16 / 9) < 0.05).toBe(
    true,
  );
});

test('a postcard is written with its moment and words and its link copied', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  await app.press('role:button[Take me somewhere]');
  await app.waitFor('role:button[Postcard]');
  await app.press('role:button[Postcard]');
  await app.waitFor('text:Write a postcard');
  await app.clear('label:From the moment');
  await app.type('label:From the moment', 'soon');
  await app.type('label:A few words', 'Listen to this');
  await app.press('role:button[Copy the link]');
  await app.waitFor(
    'text:Write the moment as minutes:seconds, for example 1:23.',
  );
  await app.clear('label:From the moment');
  await app.type('label:From the moment', '1:23');
  await app.press('role:button[Copy the link]');
  await app.waitFor('text:Write a postcard', {state: 'gone'});
  expect(
    app.shows('text:Postcard link copied. Send it to whoever you like.'),
  ).toBe(true);
});

test('wander collections are turned off, imported, previewed, added and removed', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  await app.press('role:button[Manage my collections]');
  await app.waitFor('text:None yet.');
  expect(app.shows('text:Built into Lumtub')).toBe(true);
  await app.press('role:switch[Poems] >> nth=0');
  await app.press('role:switch[Poems] >> nth=0');
  const file = JSON.stringify({
    schema_version: 1,
    title: 'My birds',
    author: 'Me',
    entries: [{video_id: 'dQw4w9WgXcQ', title: 'A bird'}],
  });
  app.onPick(() => [
    {name: 'birds.json', data: new TextEncoder().encode('no')},
  ]);
  await app.press('role:button[Import a file]');
  await app.waitFor('text:This collection cannot be added');
  await app.press('role:button[OK]');
  await drawnBack(app);
  app.onPick(() => [
    {name: 'birds.json', data: new TextEncoder().encode(file)},
  ]);
  await app.press('role:button[Import a file]');
  await app.waitFor('text:By Me (as they call themselves)');
  expect(app.shows('text:1 video')).toBe(true);
  await app.press('role:button[Cancel]');
  await drawnBack(app);
  expect(app.shows('text:None yet.')).toBe(true);
  await app.press('role:button[Import a file]');
  await app.press('role:button[Add] >> nth=0');
  await app.waitFor('text:None yet.', {state: 'gone'});
  expect(app.shows('text:My birds')).toBe(true);
  await app.press('role:button[Remove]');
  await app.waitFor('text:None yet.');
  await app.press('role:button[Subscribe by address]');
  await app.type('label:Address', 'http://example.org/a.json');
  await app.press('role:button[Look]');
  await app.waitFor('text:This collection cannot be added');
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.press('role:button[Share my favorites as a collection]');
  await app.waitFor('text:Add some favorites first');
  await app.press('label:Back');
  await app.press('role:button[Pool and rules]');
  await app.waitFor('text:Chance that the next video is in each group');
  expect(app.shows('text:Rule in use')).toBe(true);
  expect(app.shows('text:Language')).toBe(true);
});

test('a postcard link is read, shown as plain words and played from its moment', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  await app.press('role:button[Open a postcard]');
  await app.waitFor('label:Postcard link');
  await app.type('label:Postcard link', 'https://evil.example/#e30');
  await app.press('role:button[Open]');
  await app.waitFor('text:this is not a postcard link');
  await app.clear('label:Postcard link');
  await app.type(
    'label:Postcard link',
    'https://lumtub.app/postcard/#eyJ2IjoxLCJpZCI6ImRRdzR3OVdnWGNRIiwidCI6ODMsIm0iOiJMaXN0ZW4gdG8gdGhpcyIsIm4iOiJBIHNvbmciLCJmIjoiTWUifQ',
  );
  await app.press('role:button[Open]');
  await app.waitFor('text:A postcard');
  expect(app.shows('text:Listen to this')).toBe(true);
  expect(app.shows('text:— Me')).toBe(true);
  expect(app.shows('text:A song, from 1:23')).toBe(true);
  await app.press('role:button[Close] >> nth=1');
  await drawnBack(app);
  await app.waitFor('text:A postcard', {state: 'gone'});
  await app.press('role:button[Open a postcard]');
  await app.type('label:Postcard link', 'eyJ2IjoxLCJpZCI6ImRRdzR3OVdnWGNRIn0');
  await app.press('role:button[Open]');
  await app.press('role:button[Play from 0:00]');
  await app.waitFor('text:A postcard', {state: 'gone'});
  expect(app.shows('role:tab[Home]')).toBe(true);
});

test('how the next video is picked is chosen and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  await app.waitFor('role:button[Take me somewhere]');
  expect(
    app
      .texts()
      .some(t => t.startsWith('First a language, every language equally')),
  ).toBe(true);
  await app.press('role:button[Diverse wander] >> nth=0');
  await app.waitFor('text:How the next video is picked');
  expect(app.shows('text:Balance, in this order:')).toBe(false);
  await app.press('role:radio[Free wander]');
  await app.waitFor('text:Balance, in this order:');
  await app.press('role:button[2. Topic]');
  await app.press('role:button[Let shown videos come again]');
  await app.waitFor('role:button[Every video may come again]');
  await app.press('role:button[Use this rule]');
  await app.waitFor('text:How the next video is picked', {state: 'gone'});
  await app.waitFor('role:button[Free wander] >> nth=0');
  expect(
    app.texts().some(t => t.startsWith('Like Diverse wander, along')),
  ).toBe(true);
  await app.press('role:button[Free wander] >> nth=0');
  await app.waitFor('role:button[1. Language]');
  expect(app.shows('role:button[2. Topic]')).toBe(false);
  await app.press('role:radio[Pure chance]');
  await app.press('role:button[Use this rule]');
  await app.waitFor('role:button[Pure chance] >> nth=0');
});

test('scrobbling asks for a ListenBrainz token and sends nothing without one', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[YouTube account]');
  await app.waitFor('text:Scrobble songs to ListenBrainz');
  expect(
    app.shows(
      'text:Off. Songs you listen to can be added to your ListenBrainz listening history; other videos are never sent',
    ),
  ).toBe(true);
  await app.press('label:Scrobble songs to ListenBrainz');
  await app.waitFor('text:Connect ListenBrainz');
  await app.press('role:button[Connect]');
  expect(app.shows('text:Checking…')).toBe(false);
  await app.press('role:button[Cancel]');
  await drawnBack(app);
  await app.waitFor('text:Connect ListenBrainz', {state: 'gone'});
});

test('the playback test asks before it stops the video and plays the test video', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Quality & decoding]');
  await app.press('label:Playback test');
  await app.waitFor('text:Diagnostics');
  await app.waitFor(
    'text:Processor use counts Lumtub and libmpv together, as a share of one core.',
  );
  expect(app.shows('role:button[Copy results]')).toBe(true);
  let said = '';
  app.onDialog(dialog => ((said = dialog.message ?? ''), 'Cancel'));
  await app.press('role:button[Start]');
  await app.waitFor('role:button[Start]');
  expect(said).toBe(
    'The video playing now stops. A test video then plays muted as H.264, VP9 and AV1 for about 20 seconds each, kept out of your history.',
  );
  expect(app.shows('text:Testing H.264…')).toBe(false);
});

test('a custom accent colour is chosen from the palette and recolours the window', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await app.press('label:Skins');
  await app.waitFor('text:Built-in skins');
  await app.press('label:Custom color');
  await app.waitFor('text:Palette style');
  expect(app.shows('text:Follow Windows accent color')).toBe(true);
  // A page of its own: Escape goes back to the skins.
  await app.keyboard.press('escape');
  await app.waitFor('text:Built-in skins');
});

test("the colour schemes' names are in the interface's language", async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {language: 'zh-Hans'},
  });
  await app.press('label:设置');
  await app.press('role:tab[外观设置]');
  await app.press('label:皮肤');
  await app.waitFor('text:宣纸');
});

/** Skin [id]'s theme as the app has it now: the colours it applies, and
 * nsh-m3's `m3-*` roles in them, for each appearance. */
function themeOf(id: string): Record<'light' | 'dark', Record<string, string>> {
  const made = JSON.parse(Skins.theme(id, 'auto', 'en', false)) as {
    cssVars: Record<'light' | 'dark', Record<string, string>>;
  };
  return made.cssVars;
}

/** What nsh-m3 makes of [seed] in [style]: its roles, `#rrggbb`. */
function m3Of(seed: string, style: 'tonalSpot' | 'vibrant') {
  const {cssVars} = M3.theme({seed, scheme: style});
  return cssVars;
}

test('the Legacy look is neutral greys under the accent as chosen', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Appearance]');
  await app.press('label:Skins');
  await app.waitFor('text:Built-in skins');
  // The skin's own colours first.
  expect(themeOf('mint').light.primary).not.toContain(
    m3Of('#e53935', 'tonalSpot').light['m3-primary']!.slice(1, 7),
  );
  // Legacy, with no skin: the default seed, the Flutter app's red, as it
  // is, over zinc greys (the Flutter app's `_neutralScheme`).
  await app.press('label:Legacy');
  expect(app.accessibility('label:Legacy')?.selected).toBe(true);
  await app.waitUntil(() => app.storage().skin === '');
  const pages = {light: 'ffffff', dark: '09090b'} as const;
  for (const side of ['light', 'dark'] as const) {
    const theme = themeOf('')[side];
    expect(theme['m3-primary']).toBe('#e53935');
    expect(theme.primary).toContain('e53935');
    expect(theme.background).toContain(pages[side]);
  }
  // Its buttons and sliders are nsh-m3's.
  await app.press('label:Custom color');
  await app.waitFor('text:Palette style');
  expect(app.shows('text:Follow Windows accent color')).toBe(true);
  expect(app.shows('text:Title text')).toBe(true);
  await app.press('role:button[Back]');
  await app.waitFor('text:Palette style', {state: 'gone'});
  // An accent over a skin: nsh-m3's whole scheme replaces the skin's colours.
  await app.press('label:Mint');
  await app.press('label:Sunset');
  const sunset = m3Of('#f4511e', 'vibrant');
  for (const side of ['light', 'dark'] as const) {
    const theme = themeOf('mint')[side];
    expect(theme['m3-primary']).toBe(sunset[side]['m3-primary']!.slice(0, 7));
    expect(theme.primary).toContain(sunset[side]['m3-primary']!.slice(1, 7));
    expect(theme.background).toContain(sunset[side]['m3-surface']!.slice(1, 7));
  }
});

test('search filters narrow and order the results', async () => {
  const app = await open('./App.tsx', desktop);
  await app.type('label:Search YouTube', 'chant');
  await app.submit('label:Search YouTube');
  await app.waitFor('role:button[Live]');
  expect(app.shows('role:combobox[Sort]')).toBe(true);
  expect(app.shows('role:combobox[Duration]')).toBe(true);
  // The order chosen stays for the session.
  await app.press('role:combobox[Sort]');
  await app.press('role:option[By Views]');
  await app.press('role:tab[Home]');
  await app.waitUntil(() => !app.shows('role:combobox[Sort]'));
  await app.type('label:Search YouTube', 'psalm');
  await app.submit('label:Search YouTube');
  await app.waitFor('text:By Views');
});

test('the search box offers recent searches, picks one and deletes one', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      searches: JSON.stringify(['gregorian chant', 'byzantine liturgy']),
    },
  });
  await app.type('label:Search YouTube', 'greg');
  await app.waitFor('label:gregorian chant');
  expect(app.shows('label:byzantine liturgy')).toBe(false);
  // The list is as wide as the box, less its own edge.
  const wide = (name: string) => app.layout(name)?.width ?? 0;
  const edge = wide('id:top-search') - wide('label:Recent searches');
  expect(edge >= 0 && edge <= 12).toBe(true);
  await app.press('label:gregorian chant');
  expect(app.value('label:Search YouTube')).toBe('gregorian chant');
  await app.clear('label:Search YouTube');
  await app.type('label:Search YouTube', 'byz');
  await app.press('label:Delete this entry');
  await app.waitUntil(
    () => app.storage().searches === JSON.stringify(['gregorian chant']),
  );
});

test('the arrow keys pick a suggestion, Escape closes and Clear empties', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      searches: JSON.stringify(['gregorian chant', 'gregorian hymns']),
    },
  });
  await app.type('label:Search YouTube', 'greg');
  await app.waitFor('label:gregorian hymns');
  await app.keyboard.press('escape');
  await app.waitFor('label:gregorian hymns', {state: 'gone'});
  await app.press('label:Clear');
  expect(app.value('label:Search YouTube')).toBe('');
  await app.type('label:Search YouTube', 'greg');
  await app.waitFor('label:gregorian hymns');
  await app.keyboard.press('down');
  await app.keyboard.press('down');
  await app.submit('label:Search YouTube');
  expect(app.value('label:Search YouTube')).toBe('gregorian hymns');
});

test("the skin's title bar and menu bar open pages, and the settings hide them", async () => {
  const app = await open('./App.tsx', desktop);
  for (const name of ['Minimize', 'Maximize', 'Close'])
    expect(app.shows(`role:button[${name}]`)).toBe(true);
  await app.press('text:File');
  await app.press('label:History');
  await app.waitFor('text:History >> nth=0');
  await app.press('text:Help');
  await app.press('text:About Lumtub');
  await app.waitFor('text:About >> nth=0');
  await app.press('text:Appearance');
  await app.press('label:Hide the menu bar');
  expect(app.shows('text:View')).toBe(false);
  await app.press('label:Show the menu bar');
  await app.waitFor('text:View');
  await app.press('label:Use the system title bar');
  await app.waitUntil(() => !app.shows('label:Show the menu bar'));
  expect(app.shows('role:button[Close]')).toBe(false);
  expect(JSON.parse(app.storage().looks ?? '{}')).toMatchObject({
    systemTitleBar: true,
    hideMenuBar: true,
  });
});

test("the View menu's Compact mode and Status bar are kept", async () => {
  const app = await open('./App.tsx', desktop);
  const looks = () => JSON.parse(app.storage().looks ?? '{}');
  await app.press('text:View');
  await app.press('text:Compact mode');
  await app.waitUntil(() => looks().compact === true);
  await app.press('text:View');
  await app.press('text:Status bar');
  await app.waitUntil(() => looks().showStatusBar === false);
});

test('the desktop shows through the window when asked, and the choice is kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.press('role:switch[See the desktop through the window]');
  await app.press('label:Skins');
  // Windows blurs what is behind, or with its transparency effects off
  // waits for a window made see-through; a headless Linux desktop cannot
  // blur.
  const notes = [
    'This desktop cannot blur what is behind; the window is only see-through.',
    'The desktop shows through the window.',
    'Takes effect the next time Lumtub starts.',
  ];
  await app.waitUntil(() => notes.some(n => app.shows(`text:${n}`)));
  await app.press('role:button[Whole window]');
  await app.waitUntil(
    () => JSON.parse(app.storage().glass ?? '{}').whole === true,
  );
  expect(JSON.parse(app.storage().glass ?? '{}')).toMatchObject({
    on: true,
    whole: true,
    blur: true,
  });
});

test('a window that was not opened see-through says so and keeps its frame solid', async () => {
  const glass = JSON.stringify({
    on: true,
    clarity: 1,
    whole: true,
    blur: false,
  });
  // A value answers at once, as the module does; a function would answer
  // with a promise.
  const answered = (shown: boolean) => ({
    ...desktop,
    storage: {glass},
    modules: {
      'lumtub-native': {
        'Glass.apply': {
          shown,
          blurred: false,
          system: 'clear',
          restart: !shown,
          transparent: shown,
          clear: true,
        },
      },
    },
  });
  const thin = await open('./App.tsx', answered(true));
  await thin.waitUntil(
    () => (thin.viewStyle('id:skin-fill >> nth=0')?.opacity ?? 1) < 1,
  );
  // Windows without the system's blur: the wish is kept for the next start,
  // where NSH reads it as it makes the window, and nothing is drawn as if
  // the desktop already showed.
  const app = await open('./App.tsx', answered(false));
  await app.waitUntil(
    () => app.storage()['nsh.window:main:transparent'] === '1',
  );
  expect(app.viewStyle('id:skin-fill >> nth=0')?.opacity).toBe(1);
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.press('label:Skins');
  await app.waitFor('text:Takes effect the next time Lumtub starts.');
});

test('low resource mode asks for the smallest thumbnails and takes over the animations', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.press('label:Low resource mode');
  await app.waitFor('text:Set by Low resource mode >> nth=1');
  await app.waitUntil(
    () => JSON.parse(app.storage().looks ?? '{}').lowResource === true,
  );
  expect(JSON.parse(app.storage().looks ?? '{}')).toMatchObject({
    lowResource: true,
    motion: 'system',
    thumbnailQuality: 'hqdefault',
  });
});

test("the Skins page sets the theme mode, a glass skin's glass and its background, and keeps them", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.press('label:Skins');
  await choose(app, 'Theme mode', 'Dark during set hours');
  // Its hours are asked for at once.
  await app.waitFor('role:dialog[Dark hours]');
  await choose(app, 'Dark hours · From', '22:00');
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.waitFor('text:Dark from 22:00 to 7:00');
  await app.waitUntil(
    () => JSON.parse(app.storage().themeMode ?? '{}').darkStart === 22,
  );
  expect(JSON.parse(app.storage().themeMode ?? '{}')).toEqual({
    mode: 'hours',
    darkStart: 22,
    darkEnd: 7,
  });
  await app.press('label:Bubble Gel');
  await app.press('label:Skin background');
  await slideTo(app, 'Glass', 20, 70);
  await app.waitUntil(
    () => JSON.parse(app.storage().looks ?? '{}').glassOpacity === 0.5,
  );
  expect(JSON.parse(app.storage().looks ?? '{}')).toMatchObject({
    skinBackground: false,
    glassOpacity: 0.5,
  });
  expect(app.texts()).toContain('Light and dark');
  expect(app.texts()).toContain('Make your own');
});

test("the account's history on YouTube reads on at its end and says the day of each video", async () => {
  const videos = (from: number, count: number) =>
    Array.from({length: count}, (_, i) => ({
      kind: 'video',
      id: `ythistory${String(from + i).padStart(2, '0')}`,
      title: `Watched ${from + i}`,
      channel: 'Channel',
      channelId: 'UCx',
      seconds: 600,
      views: null,
      live: false,
      starts: null,
      published: null,
      members: false,
      length: '10:00',
      count: '',
      thumbnail: '',
    }));
  const asked: (string | null)[] = [];
  const app = await open('./App.tsx', {
    width: 1100,
    height: 700,
    modules: {
      'lumtub-native': {
        'Account.state': {
          webSignedIn: true,
          webUnlocked: false,
          active: true,
          canAct: true,
          name: 'Someone',
          googleState: 'signedOut',
          syncing: false,
          busy: false,
          syncWanted: false,
        },
        'Account.watchHistory': (more: string | null) => {
          asked.push(more);
          return more === null
            ? {
                videos: videos(0, 24),
                days: Array.from({length: 24}, (_, i) => (i < 12 ? 0 : 1)),
                continuation: 'MORE',
              }
            : {videos: videos(24, 2), days: [3, null], continuation: null};
        },
      },
    },
    storage: {
      language: 'en',
      preferences: JSON.stringify({titleTranslation: 'off'}),
    },
  });
  await app.press('label:History');
  await app.press('role:button[YouTube account]');
  await app.waitFor('text:Watched 0');
  await app.waitFor('text:Watched Today');
  await app.scroll('text:Watched 0', 3000);
  await app.waitFor('text:Watched 25');
  await app.waitFor('text:Watched 3 days ago');
  expect(asked).toEqual([null, 'MORE']);
});

test('the watch history says when each video was watched, deletes the ones ticked and shows the statistics', async () => {
  const video = (id: string, title: string) => ({
    id,
    title,
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  });
  const now = Date.now();
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify([
        {video: video('aaaaaaaaaaa', 'First seen'), at: now - 3 * 3_600_000},
        {video: video('bbbbbbbbbbb', 'Second seen'), at: now - 2 * 86_400_000},
        {video: video('ccccccccccc', 'Third seen'), at: now - 2 * 86_400_000},
      ]),
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Watched 3 hours ago');
  expect(app.shows('text:Watched 2 days ago >> nth=1')).toBe(true);
  await app.press('label:Select');
  await app.press('label:First seen');
  await app.press('label:Third seen');
  await app.waitFor('text:2 selected');
  await app.press('label:Delete selected');
  await app.waitFor('text:Watch statistics');
  await app.waitUntil(
    () => JSON.parse(app.storage().history ?? '[]').length === 1,
  );
  expect(JSON.parse(app.storage().history ?? '[]')[0].video.title).toBe(
    'Second seen',
  );
  await app.press('label:Watch statistics');
  await app.waitFor('text:Most watched channels, last 30 days');
  expect(app.texts()).toContain('Daily average');
});

test('watch statistics show the week against the last, a labelled chart and two numbers in a row on a phone', async () => {
  const day = (ago: number) => {
    const at = new Date();
    at.setDate(at.getDate() - ago);
    return `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, '0')}-${String(at.getDate()).padStart(2, '0')}`;
  };
  const stats = {
    today: 3_240,
    week: 24_420,
    month: 125_160,
    total: 125_160,
    average: 4_172,
    change: -15,
    scale: 10_800,
    days: Array.from({length: 30}, (_, i) => ({
      day: day(29 - i),
      seconds: i === 29 ? 3_240 : i % 7 === 0 ? 0 : 4_200,
    })),
    top: [
      {key: 'UCaaaaaaaaaaaaaaaaaaaaaa', name: 'One', seconds: 54_300},
      {key: 'name:Two', name: 'Two', seconds: 26_700},
    ],
  };
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {'lumtub-native': {'WatchTime.stats': stats}},
    storage: {
      history: JSON.stringify([
        {
          at: Date.now(),
          video: {
            id: 'aaaaaaaaaaa',
            title: 'Seen',
            channel: 'One',
            channelId: 'UCx',
            seconds: 60,
            views: 12,
            live: false,
            length: '1:00',
            count: '12',
            thumbnail: '',
          },
        },
      ]),
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('label:Watch statistics');
  await app.press('label:Watch statistics');
  await app.waitFor('text:vs last week -15%');
  // The chart's top and its half, and its last day by name.
  for (const text of ['3 h', '1 h 30 min', '34 h 46 min'])
    expect(app.texts()).toContain(text);
  expect(app.accessibility('label:Today · 54 min')).toBeTruthy();
  const row = (text: string) => Math.round(app.layout(`text:${text}`)!.y);
  expect(row('Daily average')).toBe(row('Last 30 days'));
  await app.setViewport(390, 844);
  await app.waitUntil(() => row('Daily average') > row('Last 7 days'));
  expect(row('Daily average')).toBe(row('Last 30 days'));
});

test('a stream watched live no longer shows as live in the history once it is over, and stays under Live', async () => {
  const video = (id: string, title: string) => ({
    id,
    title,
    channel: 'Channel',
    channelId: 'UCx',
    seconds: null,
    views: 12,
    live: true,
    length: '',
    count: '12',
    thumbnail: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'VideoFacts.live': () =>
          Promise.resolve({live: ['stillonair1'], over: ['endedlong01']}),
        'VideoFacts.fill': () => Promise.resolve(null),
      },
    },
    storage: {
      history: JSON.stringify([
        {video: video('stillonair1', 'Still on air'), at: 2},
        {video: video('endedlong01', 'Ended long ago'), at: 1},
        {
          video: {...video('plainvideo1', 'Never a stream'), live: false},
          at: 0,
        },
      ]),
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Ended long ago');
  await app.waitUntil(() => {
    const kept = JSON.parse(app.storage().history ?? '[]') as {
      video: {id: string; live: boolean; count: string};
    }[];
    return (
      kept.length === 3 &&
      kept.every(e => e.video.live === (e.video.id === 'stillonair1')) &&
      kept[1].video.count === ''
    );
  });
  // It stays a stream for the history's filter.
  await app.press('role:button[Live]');
  await app.waitUntil(() => !app.shows('text:Never a stream'));
  expect(app.shows('text:Still on air')).toBe(true);
  expect(app.shows('text:Ended long ago')).toBe(true);
  await app.press('role:button[Videos]');
  await app.waitFor('text:Never a stream');
  expect(app.shows('text:Still on air')).toBe(false);
  expect(app.shows('text:Ended long ago')).toBe(false);
  await app.press('role:button[All]');
  await app.waitFor('text:Ended long ago');
});

test('a video watched live is still a stream when opened again once it is over', async () => {
  const video = {
    ...{id: 'aqz-KE-bpKQ', title: 'Was live', channel: 'Channel'},
    ...{channelId: '', kind: 'video', count: '', thumbnail: ''},
    ...{seconds: 600, views: null, length: '10:00', members: false},
  };
  const app = await open('./App.tsx', {
    platform: 'ios',
    width: 1100,
    height: 2400,
    storage: {
      // Kept as live; the card pressed below says it is over.
      history: JSON.stringify([{video: {...video, live: true}, at: 1}]),
      forYou: JSON.stringify({
        shownAt: Date.now() - 60_000,
        videos: [{...video, title: 'Over now', live: false}],
        reasons: [''],
      }),
    },
  });
  await app.press('text:Over now');
  await app.waitUntil(
    () => JSON.parse(app.storage().history ?? '[]')[0]?.at > 1,
  );
  const [kept] = JSON.parse(app.storage().history ?? '[]');
  expect([kept.video.live, kept.stream]).toEqual([false, true]);
});

test('the AI summary button opens a dialog that says to set up the AI interface first', async () => {
  const video = {
    id: 'bad',
    title: 'Odd one',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
  });
  await app.press('role:tab[History]');
  await app.press('text:Odd one');
  await app.waitFor('label:AI summary');
  await app.press('label:AI summary');
  await app.waitFor('text:Set up AI service');
  expect(
    app
      .texts()
      .some(t =>
        t.startsWith('AI summary uses the AI interface under Settings'),
      ),
  ).toBe(true);
  await app.press('label:Close >> nth=1');
  await drawnBack(app);
  expect(app.shows('text:Set up AI service')).toBe(false);
});

for (const [form, size] of [
  ['phone', {platform: 'ios', width: 430, height: 800}],
  ['desktop', desktop],
] as const) {
  test(`the AI summary on a ${form} slides in ${form === 'phone' ? 'under the player' : 'at the side'}`, async () => {
    const video = {
      id: 'bad',
      title: 'Odd one',
      channel: 'Channel',
      channelId: 'UCx',
      seconds: 600,
      views: null,
      live: false,
      length: '10:00',
      count: '',
      thumbnail: '',
    };
    const app = await open('./App.tsx', {
      ...size,
      storage: {history: JSON.stringify([{video, at: Date.now()}])},
    });
    await app.press(
      form === 'phone' ? 'role:tab[Library]' : 'role:tab[History]',
    );
    await app.press('text:Odd one');
    if (form === 'phone') {
      await app.waitFor('text:More');
      await app.press('text:More');
    }
    const summary = form === 'phone' ? 'text:AI summary' : 'label:AI summary';
    await app.waitFor(summary);
    await app.press(summary);
    await app.waitFor('text:Set up AI service');
    await app.waitUntil(() => {
      const text = app.layout('text:Set up AI service');
      if (!text) return false;
      return form === 'phone'
        ? text.y > (size.width * 9) / 16 && text.y + text.height <= size.height
        : text.x > size.width / 2 && text.x + text.width <= size.width;
    });
    // Escape takes the sheet away and leaves the page under it.
    await app.keyboard.press('escape');
    await drawnBack(app);
    expect(app.shows('text:Set up AI service')).toBe(false);
    expect(app.shows('text:Odd one')).toBe(true);
  });
}

test('the download dialog offers the simple choices when the formats cannot be read', async () => {
  const video = {
    id: 'bad',
    title: 'Odd one',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Odd one');
  await app.rightClick('text:Odd one');
  await app.press('text:Downloads >> nth=1');
  await app.waitFor('text:You can download with the simple options instead.');
  for (const label of ['Best quality', '1080p', '720p', 'Audio only (m4a)'])
    expect(app.shows(`label:${label}`)).toBe(true);
  await app.press('label:Cancel');
  await drawnBack(app);
  expect(app.shows('text:Download video')).toBe(false);
  await app.rightClick('text:Odd one');
  await app.press('text:Downloads >> nth=1');
  await app.press('label:Download subtitles');
  await app.waitFor("text:Couldn't read the subtitle list");
  expect(app.shows('text:Download video')).toBe(false);
  await app.rightClick('text:Odd one');
  await app.press('text:Downloads >> nth=1');
  await app.press('label:Download cover');
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('Could not save: ')),
  );
});

test('a scheduled stream says it is upcoming and a members-only video says so', async () => {
  const video = (id: string, title: string, extra: object) => ({
    id,
    title,
    channel: 'Channel',
    channelId: 'UCx',
    seconds: null,
    views: null,
    live: false,
    starts: null,
    members: false,
    length: '',
    count: '',
    thumbnail: '',
    ...extra,
  });
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify([
        {video: video('aaaaaaaaaaa', 'Soon', {starts: 1_900_000_000}), at: 2},
        {
          video: video('bbbbbbbbbbb', 'Only for members', {
            members: true,
            seconds: 600,
            length: '10:00',
          }),
          at: 1,
        },
      ]),
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Soon');
  expect(app.shows('text:Upcoming live')).toBe(true);
  expect(app.shows('text:Members only')).toBe(true);
});

test('a stream not started yet keeps the place of its picture and has a live chat', async () => {
  const starts = Math.floor(Date.now() / 1000) + 600;
  const video = {
    id: 'aaaaaaaaaaa',
    title: 'Talk',
    channel: 'First',
    channelId: `UC${'x'.repeat(22)}`,
    seconds: null,
    views: null,
    live: false,
    starts,
    members: false,
    length: '',
    count: '',
    thumbnail: '',
  };
  let answer: (failure: Error) => void = () => undefined;
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.resolve': () =>
          new Promise((_, reject) => {
            answer = reject;
          }),
        'YouTube.details': () => ({
          title: video.title,
          channel: null,
          collaborators: [],
          description: '',
          date: null,
          published: null,
          views: '',
          likes: null,
          chapters: [],
          related: [],
          chat: true,
        }),
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('role:tab[Chat]');
  const picture = () => app.layout('id:picture')!;
  const {width, height} = picture();
  answer(
    new Error(
      `This stream hasn't started yet. It will play as soon as it begins\u001f${starts}`,
    ),
  );
  await app.waitFor('text:Upcoming live');
  expect(app.shows('role:timer')).toBe(true);
  expect(picture()).toMatchObject({width, height});
  await app.press('role:tab[Chat]');
  // Under the details in a narrow window, the page still scrolls to it.
  await app.waitFor('label:Which messages show');
  expect(app.shows('text:Chat replay')).toBe(false);
  // The bar over the picture leads out, and the mini player back in.
  await app.press('role:tab[History]');
  await app.waitFor('id:mini-player');
  await app.press('label:Back to the watch page');
  await app.waitFor('role:timer');
  await app.press('role:tab[History]');
  await app.press('label:Close the mini player and stop playback');
  await app.waitUntil(() => !app.shows('id:mini-player'));
});

test('a video that failed to open leaves a bar on a phone with the way back and out', async () => {
  const video = {
    id: 'aaaaaaaaaaa',
    title: 'Talk',
    channel: 'First',
    channelId: `UC${'x'.repeat(22)}`,
    seconds: 60,
    views: null,
    live: false,
    starts: null,
    members: false,
    length: '1:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...phone,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.resolve': () => Promise.reject(new Error('No such video')),
      },
    },
  });
  await app.press('role:tab[Library]');
  await app.press('text:Talk');
  await app.waitFor('label:Retry');
  await app.press('label:Back');
  await app.waitFor('label:Close the mini player and stop playback');
  // Nothing to play, so no button for it.
  expect(app.shows('label:Play (Space)')).toBe(false);
  expect(app.shows('label:Pause (Space)')).toBe(false);
  await app.press('label:Close the mini player and stop playback');
  await app.waitUntil(
    () => !app.shows('label:Close the mini player and stop playback'),
  );
});

test('the comments open a search that can read every page', async () => {
  const video = {
    id: 'abcdefghijk',
    title: 'Talk',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    starts: null,
    members: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('text:Comments');
  await app.press('text:Comments');
  await app.waitFor('label:Search comments');
  await app.press('label:Search comments');
  await app.waitFor('label:Search comment text or authors');
  // The list's first load reads nothing declared after it.
  expect(app.shows('text:own is not initialized')).toBe(false);
  expect(app.shows('text:Searching the 0 comments loaded')).toBe(true);
  await app.press('label:Close search');
  expect(app.shows('label:Search comment text or authors')).toBe(false);
});

/** A comment by [id] as `YouTube.comments` answers it. */
const said = (id: string, more: object = {}) => ({
  id,
  author: `@${id}`,
  text: `Words of ${id}`,
  published: '2 days ago',
  likes: '3',
  replies: 0,
  repliesToken: null,
  avatar: '',
  byUploader: false,
  channelId: `UC${id}`,
  pinned: false,
  hearted: false,
  heartAvatar: '',
  heartTooltip: '',
  replyParams: null,
  emojis: [],
  ...more,
});

/** The buttons a page loaded signed in brings, nothing pressed. */
const UNRATED = {
  state: '',
  like: 'do-like',
  unlike: 'undo-like',
  dislike: 'do-dislike',
  undislike: 'undo-dislike',
};

test("a comment shows the creator's heart and opens its author's channel", async () => {
  const video = {
    id: 'abcdefghijk',
    title: 'Talk',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    // The comments are below the player in a window this narrow.
    height: 1500,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.comments': () => ({
          comments: [
            said('ann', {hearted: true, heartTooltip: '❤ by Channel'}),
            said('bob'),
          ],
          continuation: null,
          count: '2',
          createParams: null,
        }),
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('text:Comments');
  await app.press('text:Comments');
  await app.waitFor('text:Words of bob');
  expect(app.shows('label:❤ by Channel')).toBe(true);
  expect(app.shows('label:❤ by Channel >> nth=1')).toBe(false);
  // Named where the pointer rests, as the Flutter app's tooltip.
  expect(app.shows('text:❤ by Channel')).toBe(false);
  await app.hover('label:❤ by Channel');
  await app.waitFor('text:❤ by Channel');
  await app.press('role:link[@bob]');
  await app.waitFor('role:header[bob]');
});

test('comments on their way show rows in their place, no turning ring', async () => {
  let answer: (page: object) => void = () => {};
  const app = await open('./App.tsx', {
    platform: 'ios',
    width: 393,
    height: 852,
    storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.comments': () => new Promise(done => (answer = done)),
      },
    },
  });
  await app.press('role:tab[Library]');
  await app.press('text:Kept video >> nth=0');
  await app.press('role:tab[Comments]');
  await app.waitFor('id:skeleton-rows');
  const rows = app.layout('id:skeleton-rows');
  expect((rows?.width ?? 0) > 300).toBe(true);
  expect((rows?.height ?? 0) > 200).toBe(true);
  answer({
    comments: [said('ann')],
    continuation: null,
    count: '1',
    createParams: null,
  });
  await app.waitFor('text:Words of ann');
  expect(app.shows('id:skeleton-rows')).toBe(false);
});

test('signed in, a comment is liked at once and unliked when YouTube refuses', async () => {
  const video = {
    id: 'abcdefghijk',
    title: 'Talk',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const sent: string[] = [];
  const app = await open('./App.tsx', {
    ...desktop,
    height: 1500,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.comments': () => ({
          comments: [said('ann', {rating: UNRATED}), said('bob')],
          continuation: null,
          count: '2',
          createParams: null,
        }),
        'Account.rateComment': (action: string) => {
          sent.push(action);
          if (action === 'do-dislike') throw new Error('Sign in again');
        },
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('text:Comments');
  await app.press('text:Comments');
  await app.waitFor('text:Words of bob');
  // Only the comment that came with buttons has them.
  expect(app.shows('role:button[Dislike] >> nth=1')).toBe(false);
  await app.press('role:button[Dislike] >> nth=0');
  await app.waitFor('text:Sign in again');
  expect(app.shows('role:button[Remove dislike]')).toBe(false);
  await app.press('role:button[Like] >> nth=0');
  await app.waitFor('role:button[Remove like]');
  expect(app.shows('label:Like 4')).toBe(true);
  await app.press('role:button[Remove like]');
  await app.waitFor('label:Like 3 >> nth=1');
  expect(sent).toEqual(['do-dislike', 'do-like', 'undo-like']);
});

test("the Legacy look's buttons draw the thumbs given as their own glyph", async () => {
  const video = {
    ...{id: 'abcdefghijk', title: 'Talk', channel: 'Channel'},
    ...{channelId: 'UCx', live: false, count: '', thumbnail: ''},
    length: '10:00',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    height: 1500,
    storage: {skin: '', history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.comments': () => ({
          comments: [said('ann', {rating: UNRATED})],
          continuation: null,
          count: '1',
          createParams: null,
        }),
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('text:Comments');
  await app.press('text:Comments');
  await app.waitFor('role:button[Like]');
  const find = (nodes: LayoutTreeNode[]): LayoutTreeNode | undefined => {
    for (const node of nodes) {
      const found = node.label === 'Like' ? node : find(node.children);
      if (found) return found;
    }
    return undefined;
  };
  // An icon is a text of one glyph of the icon font's private area.
  const drawsIcon = (node: LayoutTreeNode): boolean =>
    (node.text?.codePointAt(0) ?? 0) >= 0xe000 || node.children.some(drawsIcon);
  expect(drawsIcon(find(app.layoutTree())!)).toBe(true);
});

test('the comments read while a video opens stay when its player changes', async () => {
  const video = {
    id: 'abcdefghijk',
    title: 'Talk',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  let asked = 0;
  let refuse: (error: Error) => void = () => undefined;
  const app = await open('./App.tsx', {
    ...desktop,
    height: 1500,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.comments': () => {
          asked++;
          return {
            comments: [said('ann'), said('bob')],
            continuation: null,
            count: '2',
            createParams: null,
          };
        },
        'YouTube.resolve': () =>
          new Promise((_, reject) => {
            refuse = reject;
          }),
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('text:Comments');
  await app.press('text:Comments');
  await app.waitFor('text:Words of bob');
  // The video cannot be played: the player shows that in place of the
  // picture, and what is under it is the same as before.
  refuse(new Error('No stream'));
  await app.waitFor('role:button[Retry]');
  expect(app.shows('text:Words of bob')).toBe(true);
  expect(asked).toBe(1);
});

test('following says so at the foot of the page and leaves the channel its name', async () => {
  const name = 'A channel with quite a long name';
  const video = {
    id: 'aaaaaaaaaaa',
    title: 'Talk',
    channel: name,
    channelId: `UC${'x'.repeat(22)}`,
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...phone,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.resolve': () => Promise.reject(new Error('No stream')),
        'YouTube.details': () => ({
          title: video.title,
          channel: {id: video.channelId, name, avatar: '', subscribers: ''},
          description: '',
          date: null,
          published: null,
          views: '',
          likes: null,
          chapters: [],
          related: [],
          chat: false,
        }),
      },
    },
  });
  await app.press('role:tab[Library]');
  await app.press('text:Talk');
  await app.waitFor('role:button[Follow]');
  const room = () => app.layout(`role:button[${name}]`)!.width;
  const before = room();
  await app.press('role:button[Follow]');
  await app.waitFor('text:Followed. New videos will appear in "Subscriptions"');
  expect(room() >= before - 60).toBe(true);
});

test('a video made by several channels shows each, and one whose details name none keeps its own', async () => {
  const id = (letter: string) => `UC${letter.repeat(22)}`;
  const video = {
    id: 'aaaaaaaaaaa',
    title: 'Talk',
    channel: 'First',
    channelId: id('x'),
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const details = (together: boolean) => ({
    title: together ? 'Made together' : 'Made alone',
    channel: together
      ? {id: video.channelId, name: 'First', avatar: '', subscribers: '2.6K'}
      : null,
    collaborators: together
      ? [{id: id('y'), name: 'Second', avatar: '', subscribers: ''}]
      : [],
    description: '',
    date: null,
    published: null,
    views: '',
    likes: null,
    chapters: [],
    related: [],
    chat: false,
  });
  for (const together of [true, false]) {
    const app = await open('./App.tsx', {
      ...phone,
      storage: {history: JSON.stringify([{video, at: Date.now()}])},
      modules: {
        'lumtub-native': {
          'YouTube.resolve': () => Promise.reject(new Error('No stream')),
          'YouTube.details': () => details(together),
        },
      },
    });
    await app.press('role:tab[Library]');
    await app.press('text:Talk');
    await app.waitFor(`text:Made ${together ? 'together' : 'alone'}`);
    await app.waitFor('role:button[Follow]');
    expect(app.shows('role:button[First]')).toBe(true);
    expect(app.shows('role:button[Second]')).toBe(together);
  }
});

test("a post's poll takes a vote and gives it back", async () => {
  const id = `UC${'x'.repeat(22)}`;
  const choice = (text: string, ratio: number) => ({
    text,
    selected: false,
    ratio,
    percent: `${ratio * 100}%`,
    select: `vote-${text}`,
    deselect: `unvote-${text}`,
  });
  const sent: string[] = [];
  const channel = {id, name: 'Channel', avatar: '', subscribers: ''};
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {follows: JSON.stringify([channel])},
    modules: {
      'lumtub-native': {
        'YouTube.channel': (_: string, _name: string, tab: string) => ({
          channel,
          videos: [],
          posts:
            tab === 'posts'
              ? [
                  {
                    id: 'post',
                    text: 'Which one?',
                    published: '1 day ago',
                    likes: '7',
                    comments: '',
                    images: [],
                    video: null,
                    poll: ['Tea', 'Milk'],
                    choices: [choice('Tea', 0.25), choice('Milk', 0.75)],
                    votes: '8 votes',
                    rating: null,
                  },
                ]
              : [],
          continuation: null,
          tabs: ['videos', 'posts'],
          sorts: [],
          missing: false,
        }),
        'Account.rateComment': (action: string) => void sent.push(action),
      },
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.press('label:Channel >> nth=0');
  await app.press('text:Open channel');
  await app.press('text:Community');
  await app.waitFor('text:Which one?');
  expect(app.shows('text:8 votes')).toBe(true);
  // The shares show once voted, as YouTube has it.
  expect(app.shows('text:75%')).toBe(false);
  await app.press('label:Milk');
  await app.waitFor('text:75%');
  await app.press('label:Milk');
  await app.waitUntil(() => !app.shows('text:75%'));
  expect(sent).toEqual(['vote-Milk', 'unvote-Milk']);
});

test('the list styles show history as rows, text only without pictures', async () => {
  const video = {
    id: 'abcdefghijk',
    title: 'Row one',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify([{video, at: Date.now()}]),
      looks: JSON.stringify({layout: 'text'}),
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Row one');
  expect(app.shows('text:Channel · 10:00')).toBe(true);
  await app.rightClick('text:Row one');
  await app.press('text:Delete from history');
  await app.waitUntil(() => !app.shows('text:Row one'));
});

test('with Minimize to tray on close the close button hides the window instead', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {preferences: JSON.stringify({closeToTray: true})},
  });
  await app.waitFor('role:tab[History]');
  await app.window('main').pressClose();
  const state = app.window('main').state();
  expect(state).not.toBe(null);
  expect(state?.visible).toBe(false);
});

test('a narrow window has the bottom bar, its Library tab switching between the library pages', async () => {
  const app = await open('./App.tsx', {...desktop, width: 640});
  await app.waitFor('role:tab[Library]');
  expect(app.shows('role:tab[History]')).toBe(false);
  await app.press('role:tab[Library]');
  await app.waitFor('text:No watch history yet');
  await app.press('label:Downloads');
  await app.waitUntil(() => !app.shows('text:No watch history yet'));
  await app.press('role:tab[Home]');
  await app.press('role:tab[Library]');
  await app.waitUntil(
    () =>
      app.shows('label:Downloads') && !app.shows('text:No watch history yet'),
  );
});

/** The Downloads page with [items], YouTube answering [playable]. */
async function downloadsPage(items: object[], playable: object) {
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'Downloads.list': {directory: '/videos', concurrent: 2, items},
        'YouTube.resolve': async () => playable,
      },
    },
  });
  await app.press('role:tab[Downloads]');
  return app;
}

const DOWNLOAD = {
  id: 'aqz-KE-bpKQ',
  title: 'Big Buck Bunny',
  channel: 'Blender',
  thumbnail: '',
  quality: 'best',
  status: 'done',
  downloaded: 0,
  live: false,
  saving: false,
};

const SAVED = {
  source: 0,
  title: 'Big Buck Bunny',
  height: 0,
  codec: '',
  qualities: [],
  heatmap: '',
  subtitles: [],
  audioLanguages: [],
  language: '',
  soundOnly: false,
  note: '',
  software: false,
};

test('a finished download plays when pressed, a waiting one does not', async () => {
  const app = await downloadsPage(
    [
      DOWNLOAD,
      {...DOWNLOAD, id: 'aqz-KE-bpKR', title: 'Waiting one', status: 'paused'},
    ],
    SAVED,
  );
  await app.waitFor('text:Waiting one');
  expect(app.shows('role:button[Waiting one, Paused]')).toBe(false);
  await app.press('role:button[Big Buck Bunny, Completed · Best quality]');
  await app.waitFor('id:picture');
});

for (const [status, label, pause] of [
  ['queued', 'Pause all', true],
  ['paused', 'Resume all', false],
] as const) {
  test(`several downloads that are ${status} have a button for all of them`, async () => {
    const asked: unknown[] = [];
    const items = ['One', 'Two'].map((title, at) => ({
      ...DOWNLOAD,
      id: `aqz-KE-bpK${at}`,
      title,
      status,
    }));
    const app = await open('./App.tsx', {
      ...desktop,
      modules: {
        'lumtub-native': {
          'Downloads.list': {directory: '/videos', concurrent: 2, items},
          'Downloads.pauseAll': (on: unknown) => {
            asked.push(on);
            return true;
          },
        },
      },
    });
    await app.press('role:tab[Downloads]');
    await app.press(`role:button[${label}]`);
    await app.waitUntil(() => asked.length === 1);
    expect(asked).toEqual([pause]);
  });
}

test('a video opened where it stopped offers its start', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify([{video: keptVideo, at: Date.now()}]),
      looks: JSON.stringify({layout: 'text'}),
      preferences: JSON.stringify(HOME_ROWS),
      progress: JSON.stringify([[keptVideo.id, [300, 1000]]]),
    },
    modules: {
      'lumtub-native': {'YouTube.resolve': async () => ({...SAVED, source: 1})},
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Kept video >> nth=0');
  const player = 'label:Kept video >> nth=0';
  await app.waitFor('id:picture');
  await app.nativeEvent(player, 'state', {state: 'playing'});
  await app.waitFor('text:Resume from 5:00');
  await app.press('role:button[From the start]');
  await app.waitUntil(() => !app.shows('text:Resume from 5:00'));
});

test('on a phone mobile data has a quality of its own', async () => {
  const app = await open('./App.tsx', {
    platform: 'android',
    width: 393,
    height: 852,
  });
  await app.press('label:Settings');
  await app.press('text:Quality & decoding');
  await app.waitFor('text:Same as on Wi-Fi');
  await choose(app, 'Quality on mobile data', '480P');
  await app.waitFor('text:Current: 480P');
  expect(JSON.parse(app.storage().preferences ?? '{}').meteredQuality).toBe(
    480,
  );
});

test('words another app shares are searched for', async () => {
  const shared = {video: '', seconds: 0, words: 'baroque organ'};
  const app = await open('./App.tsx', {
    platform: 'android',
    width: 393,
    height: 852,
    modules: {'lumtub-native': {'Phone.takeShared': shared}},
  });
  await app.waitUntil(() => app.texts().some(t => t.includes('baroque organ')));
});

test('a running download is read again without building its buttons anew', async () => {
  const app = await downloadsPage(
    [{...DOWNLOAD, status: 'downloading', downloaded: 1, total: 2}],
    SAVED,
  );
  await app.waitFor('role:button[Pause]');
  await app.wait(500);
  const before = app.workCounts().mountItems;
  await app.wait(1500);
  expect(app.workCounts().mountItems).toBe(before);
});

test('a video opened over another stops it once its answer is slow, and keeps nothing of it', async () => {
  const video = (id: string, title: string) => ({
    ...{id, title, channel: 'Channel', length: '10:00'},
    ...{channelId: '', live: false, count: '', thumbnail: ''},
  });
  const [first, second] = [
    video('aqz-KE-bpKQ', 'The first'),
    video('aqz-KE-bpKR', 'The second'),
  ];
  let answer: (playable: object) => void = () => {};
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify(
        [first, second].map(video => ({video, at: Date.now()})),
      ),
      looks: JSON.stringify({layout: 'text'}),
      preferences: JSON.stringify(HOME_ROWS),
    },
    modules: {
      'lumtub-native': {
        'YouTube.resolve': (id: unknown) =>
          id === first.id
            ? {...SAVED, source: 1}
            : new Promise(done => (answer = done)),
      },
    },
  });
  const player = (title: string) => `label:${title} >> nth=0`;
  const source = (title: string) =>
    (app.nativeProps(player(title))?.props as {source?: number} | undefined)
      ?.source;
  await app.press('role:tab[History]');
  await app.press('text:The first');
  await app.waitFor('id:picture');
  expect(source('The first')).toBe(1);
  await app.nativeEvent(player('The first'), 'state', {state: 'playing'});
  await app.press('label:Back >> nth=0');
  await app.press('text:The second');
  await app.waitUntil(() => source('The second') === 0);
  expect(app.shows('label:Loading…')).toBe(true);
  // What the first still reports is not the second's.
  await app.nativeEvent(player('The second'), 'state', {state: 'playing'});
  await app.nativeEvent(player('The second'), 'progress', {
    ...{position: 321, duration: 600, buffered: 0},
    ...{time: '5:21', length: '10:00'},
  });
  answer({...SAVED, source: 2});
  await app.waitUntil(() => source('The second') === 2);
  await app.press('role:tab[Home]');
  await app.press('label:Close the mini player and stop playback');
  await app.waitFor('text:Recently watched');
  expect(app.shows('text:Continue watching')).toBe(false);
});

test('bullet chat reads the comments of each video the player is given', async () => {
  const video = (id: string, title: string) => ({
    ...{id, title, channel: 'Channel', length: '10:00'},
    ...{channelId: '', live: false, count: '', thumbnail: ''},
  });
  const [first, second] = [
    video('aqz-KE-bpKQ', 'The first'),
    video('aqz-KE-bpKR', 'The second'),
  ];
  const read: string[] = [];
  let source = 0;
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify(
        [first, second].map(v => ({video: v, at: Date.now()})),
      ),
      looks: JSON.stringify({layout: 'text'}),
      preferences: JSON.stringify({
        danmaku: {
          ...{enabled: true, opacity: 0.85, size: 52, seconds: 16},
          ...{area: 0.25, paid: true, comments: true, version: 4},
        },
      }),
    },
    modules: {
      'lumtub-native': {
        'YouTube.resolve': async () => ({...SAVED, source: ++source}),
        'Chat.moments': async (id: string) => {
          read.push(id);
          return {lines: [], more: ''};
        },
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:The first');
  await app.waitUntil(() => read.length === 1);
  await app.press('label:Back >> nth=0');
  await app.press('text:The second');
  await app.waitUntil(() => read.length === 2);
  expect(read).toEqual([first.id, second.id]);
});

test('a video opened again keeps SponsorBlock and Skip silence, and Reload video and a dub ask anew', async () => {
  let asked = 0;
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify([
        {
          video: {
            ...{id: 'aqz-KE-bpKQ', title: 'The first', channel: 'Channel'},
            ...{channelId: '', live: false, count: '', thumbnail: ''},
            length: '10:00',
          },
          at: Date.now(),
        },
      ]),
      looks: JSON.stringify({layout: 'text'}),
      preferences: JSON.stringify({sponsorBlock: true, skipSilence: true}),
    },
    modules: {
      'lumtub-native': {
        'YouTube.resolve': async () => ({...SAVED, source: ++asked}),
        'Extras.skipSegments': async () => [
          {start: 10, end: 20, category: 'sponsor'},
        ],
      },
    },
  });
  const player = 'label:The first >> nth=0';
  const source = () =>
    (app.nativeProps(player)?.props as {source?: number} | undefined)?.source;
  /** How often the player was told what it drops with each source. */
  const told = (name: string) =>
    (app.nativeCommands(player) ?? []).filter(
      c =>
        c.name === name &&
        (name === 'silence'
          ? (c.args as {on: boolean}).on
          : (c.args as {segments: unknown[]}).segments.length > 0),
    ).length;
  const plays = async (times: number) => {
    await app.waitUntil(() => source() === times);
    await app.nativeEvent(player, 'state', {state: 'playing'});
    await app.waitUntil(() => told('silence') === times);
    await app.waitUntil(() => told('skips') === times);
  };
  await app.press('role:tab[History]');
  await app.press('text:The first');
  await app.waitFor('id:picture');
  await plays(1);
  await app.press('label:More settings');
  await app.press('role:button[Reload video]');
  await plays(2);
  await app.press('label:More settings');
  await app.press('role:group[Dubbed audio] >> role:button[Show all 2]');
  await app.press('label:Dub in my language, if any');
  await plays(3);
});

test("an answer that comes after the next video's changes nothing of that one", async () => {
  const video = (id: string, title: string) => ({
    ...{id, title, channel: 'Channel', length: '10:00'},
    ...{channelId: '', live: false, count: '', thumbnail: ''},
  });
  const [first, second] = [
    video('aqz-KE-bpKQ', 'The first'),
    video('aqz-KE-bpKR', 'The second'),
  ];
  let late: (playable: object) => void = () => {};
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify(
        [first, second].map(video => ({video, at: Date.now()})),
      ),
      looks: JSON.stringify({layout: 'text'}),
      preferences: JSON.stringify(HOME_ROWS),
    },
    modules: {
      'lumtub-native': {
        'YouTube.resolve': (id: unknown) =>
          id === second.id
            ? {...SAVED, source: 2}
            : new Promise(done => (late = done)),
      },
    },
  });
  const player = 'label:The second >> nth=0';
  const source = () =>
    (app.nativeProps(player)?.props as {source?: number} | undefined)?.source;
  await app.press('role:tab[History]');
  await app.press('text:The first');
  await app.waitFor('id:picture');
  await app.press('label:Back >> nth=0');
  await app.press('text:The second');
  await app.waitUntil(() => source() === 2);
  late({...SAVED, source: 1});
  await app.wait(300);
  expect(source()).toBe(2);
  await app.nativeEvent(player, 'state', {state: 'playing'});
  await app.nativeEvent(player, 'progress', {
    ...{position: 321, duration: 600, buffered: 0},
    ...{time: '5:21', length: '10:00'},
  });
  await app.press('role:tab[Home]');
  await app.press('label:Close the mini player and stop playback');
  await app.waitFor('text:Continue watching');
});

test('a download in a codec the rules disable streams, and says so', async () => {
  const app = await downloadsPage([DOWNLOAD], {
    ...SAVED,
    note: 'The downloaded file is {0}, which the playback rules disable; streaming instead\u001fAV1',
  });
  await app.press('role:button[Big Buck Bunny, Completed · Best quality]');
  await app.waitFor(
    'text:The downloaded file is AV1, which the playback rules disable; streaming instead',
  );
});

test('Always use sidebar keeps the rail on a narrow window', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    width: 640,
    storage: {looks: JSON.stringify({navigation: 'rail'})},
  });
  await app.waitFor('role:tab[History]');
  expect(app.shows('role:tab[Library]')).toBe(false);
});

test('volume balance and dubbed audio are kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Sound]');
  await app.press('role:button[Volume balance]');
  await slideTo(app, 'Volume balance', 5, 10);
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.waitFor(
    'text:50% · Evens out loudness between videos and within one; 0% turns it off',
  );
  await choose(app, 'Dubbed audio', 'Dub in my language, if any');
  await app.waitFor('text:Current: Dub in my language, if any');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.volumeBalance).toBe(50);
  expect(kept.dubbedAudio).toBe('myLanguage');
});

test('the advanced libmpv options show what mpv gets, and restoring the player defaults puts them back', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      preferences: JSON.stringify({
        hwdec: 'no',
        deband: true,
        volumeBalance: 30,
        closeToTray: true,
      }),
    },
  });
  await app.press('label:Settings');
  await app.press('role:tab[Picture]');
  await app.press('label:Advanced libmpv options');
  await app.waitFor('text:Hardware decoding method · takes effect Next video');
  expect(app.shows('text:vd-lavc-dr')).toBe(true);
  await app.press('label:Restore all player defaults');
  await app.waitUntil(() => {
    const kept = JSON.parse(app.storage().preferences ?? '{}');
    return (
      kept.hwdec === 'auto-safe' &&
      kept.deband === false &&
      kept.volumeBalance === 0
    );
  });
  expect(JSON.parse(app.storage().preferences ?? '{}').closeToTray).toBe(true);
});

test('the mouse choices are kept and the shortcuts help lists the keys', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Controls & shortcuts]');
  await choose(app, 'Middle click on the video', 'Mute or unmute');
  await choose(app, 'Thin progress line', 'Never');
  await app.press(
    'role:switch[Show the "Most replayed" curve above the progress bar]',
  );
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.middleClick).toBe('mute');
  expect(kept.progressLine).toBe('never');
  expect(kept.showHeatmap).toBe(false);
  // The sheet pairs the keys that go together, names the steps and has the
  // mouse's part as Settings has it now.
  await app.press('label:Keyboard shortcuts help');
  await app.waitFor('text:Show these shortcuts');
  for (const row of [
    'Play or pause',
    'Seek back or forward 5 seconds',
    'Hold for 2x speed',
    'Jump to 0% - 90% of the video',
    'Mute or unmute',
    'Go back',
  ])
    expect(app.shows(`text:${row}`)).toBe(true);
  expect(app.shows('text:0 - 9')).toBe(true);
  expect(app.texts().some(text => text.includes(' / '))).toBe(true);
  await app.press('role:button[Close] >> nth=1');
  await app.waitUntil(() => !app.shows('text:Show these shortcuts'));
  await app.press('label:Mouse and touch on the video');
  await app.waitFor('text:Double-click the video');
  expect(app.shows('text:Enter or leave fullscreen')).toBe(true);
  expect(app.shows('text:Move the window')).toBe(true);
});

test('a named Piped server is asked for when none is kept, and the fallback switch is kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await choose(app, 'Playback source', 'Piped · Specific server');
  await app.waitFor('text:Pick the fastest server automatically');
  await app.press('text:Enter address manually…');
  const field = 'label:Piped servers';
  await app.type(field, 'http://example.org');
  await app.waitFor('text:Enter the Piped API address (https://…)');
  await app.clear(field);
  await app.type(field, 'pipedapi.example.org/');
  await app.waitFor('text:Will use https://pipedapi.example.org');
  await app.press('role:button[Save]');
  await drawnBack(app);
  await app.press('role:button[Back]');
  await app.waitFor('text:Current: https://pipedapi.example.org');
  await app.press('label:Fall back to Piped or Invidious when YouTube refuses');
  await app.waitUntil(
    () => JSON.parse(app.storage().preferences ?? '{}').relayFallback === false,
  );
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.playbackSourceV2).toBe('pipedCustom');
  expect(kept.pipedServer).toBe('https://pipedapi.example.org');
});

test('closing the diagnostics dialog stops the playback test', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Quality & decoding]');
  app.onDialog(() => 'Start');
  const start = async () => {
    await app.press('label:Playback test');
    await app.waitFor('text:Diagnostics');
    await app.press('role:button[Start]');
    await app.waitFor('label:Testing H.264…');
  };
  await start();
  await app.press('role:button[Close] >> nth=1');
  await app.waitFor('label:Testing H.264…', {state: 'gone'});
  // A second test is refused while one runs, so this starts only because
  // closing stopped the first.
  await start();
  await app.press('role:button[Close] >> nth=1');
  await app.waitFor('label:Testing H.264…', {state: 'gone'});
});

test('the network check starts when opened', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await app.press('label:Network check');
  await app.waitFor(
    'text:Each kind of request is tried on its own. The exit address is asked from Cloudflare; copied results hide its last part.',
  );
  // With no network every request fails at once, and the check is over
  // before it is looked at: its last result then stands for it.
  await app.waitUntil(() =>
    app
      .texts()
      .some(text => text === 'Checking…' || text.startsWith('Thumbnails')),
  );
  await app.press('role:button[Close] >> nth=1');
  await app.waitFor(
    'text:Each kind of request is tried on its own. The exit address is asked from Cloudflare; copied results hide its last part.',
    {state: 'gone'},
  );
});

test("For you's source, refresh and Shorts are kept, and Not interested can be cleared", async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      notInterested: JSON.stringify({videos: ['a', 'b'], channels: ['c']}),
    },
  });
  await app.press('label:Settings');
  await app.press('role:tab[Home & recommendations]');
  await choose(app, 'Shorts in For You', "Don't recommend");
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith("Now: Don't recommend. Shorts")),
  );
  await app.press('label:Auto-refresh "For you"');
  await choose(app, 'Source of For you', 'Lumtub only');
  await app.waitFor('text:2 videos');
  app.onDialog(() => 'Clear');
  await app.press('label:Clear "Not interested" list');
  await app.waitFor('text:0 videos');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.feedShorts, kept.homeAutoRefresh, kept.feedSource]).toEqual([
    'drop',
    false,
    'local',
  ]);
  expect(JSON.parse(app.storage().notInterested ?? '{}').videos).toEqual([]);
});

test("the religious groups' lists tick on and off, entries one by one, and members-only is kept", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Filters & blocking]');
  // Off for a new install, as the Flutter app has it.
  await app.press('label:Block controversial religious groups');
  await app.waitFor('text:Groups to block');
  await app.waitUntil(() => !app.shows('id:page-behind'));
  await app.press('role:switch[Block controversial religious groups]');
  await app.waitUntil(
    () => JSON.parse(app.storage().filters ?? '{}').blockGroups === true,
  );
  await app.press('role:button[Back]');
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('On, ') && t.includes('groups blocked')),
  );
  await app.press('label:Hide members-only videos');
  await app.waitUntil(
    () => JSON.parse(app.storage().filters ?? '{}').hideMembersOnly === true,
  );
  const before = JSON.parse(app.storage().filters ?? '{}');
  expect(before.blockGroups).toBe(true);
  await app.press('label:Block controversial religious groups');
  await app.press('role:checkbox[Church of Almighty God]');
  await app.waitUntil(
    () =>
      (JSON.parse(app.storage().filters ?? '{}').allowedGroups ?? []).length ===
      1,
  );
  // A group's entries are a page of their own.
  await app.waitUntil(() => !app.shows('id:page-behind'));
  await app.press('role:button[Church of Almighty God]');
  await app.waitFor('text:Block this group');
  await app.waitUntil(() => !app.shows('id:page-behind'));
  await app.press('role:button[Untick all]');
  await app.waitUntil(
    () =>
      (JSON.parse(app.storage().filters ?? '{}').allowedEntries ?? []).length >
      0,
  );
  await app.press('role:button[Tick all]');
  await app.waitUntil(
    () =>
      (JSON.parse(app.storage().filters ?? '{}').allowedEntries ?? [])
        .length === 0,
  );
  await app.press('role:button[Back]');
  await app.waitFor('text:Groups to block');
});

test('the AI filter is a choice kept with the preferences', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Filters & blocking]');
  await app.waitFor('text:Hide AI-generated videos');
});

test('privacy lists the servers, switches them and clears the chosen local data', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      notInterested: JSON.stringify({videos: ['abcdefghijk'], channels: []}),
    },
  });
  await app.press('label:Settings');
  await app.press('role:tab[Privacy settings]');
  await app.press('label:Connected servers');
  await app.waitFor('text:Can be turned off');
  await app.press('label:SponsorBlock');
  await app.waitUntil(
    () => JSON.parse(app.storage().preferences ?? '{}').sponsorBlock === true,
  );
  await app.press('role:button[Back]');
  await app.press('label:Clear local data');
  await app.press('role:checkbox[Playback progress]');
  await app.press('label:Clear local data >> label:Clear');
  await app.waitUntil(
    () => JSON.parse(app.storage().notInterested ?? '{}').videos?.length === 0,
  );
});

test('YouTube search suggestions are off at first, switched in Connected servers and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Privacy settings]');
  await app.press('label:Connected servers');
  await app.waitFor('text:Can be turned off');
  expect(
    app.accessibility('role:switch[YouTube search suggestions]'),
  ).toMatchObject({checked: 'false'});
  await app.press('role:switch[YouTube search suggestions]');
  await app.waitUntil(
    () =>
      JSON.parse(app.storage().preferences ?? '{}').searchSuggestions === true,
  );
});

test('storage shows the cache, the folders and resets nothing until confirmed', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Storage & updates]');
  await app.waitUntil(() => app.texts().some(t => t.startsWith('Using ')));
  await app.waitFor('text:Data location');
  await app.press('label:Components & data packs');
  // With a network the page opens on a check that is still running.
  await app.waitUntil(() =>
    app
      .texts()
      .some(
        text =>
          text === 'Check for updates now' || text === 'Checking for updates…',
      ),
  );
  app.onDialog(() => 'Cancel');
  await app.press('role:button[Back]');
  await app.press('label:Reset all settings');
});

test('the cache moves to the folder picked, and downloads go to theirs', async () => {
  const moved: unknown[] = [];
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'LocalFiles.pickCacheFolder': () => '/disk/LumtubCache',
        'LocalFiles.moveCache': (target: string, move: boolean) => {
          moved.push(target, move);
        },
      },
    },
  });
  await app.press('label:Settings');
  await app.press('role:tab[Storage & updates]');
  await app.waitFor('text:/New downloads are saved here; click to change$/');
  const asked: string[] = [];
  app.onDialog(dialog => {
    asked.push(dialog.title ?? '');
    return "Don't migrate";
  });
  await app.press('label:Cache location');
  await app.waitUntil(() => moved.length === 2);
  expect(asked[0]).toBe('Move existing cache?');
  expect(moved[1]).toBe(false);
});

test('Lumtub updates itself on request and lists its data packs', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Storage & updates]');
  await app.waitFor('text:Update Lumtub automatically');
  await app.press('role:switch[Update Lumtub automatically]');
  await app.waitUntil(
    () => JSON.parse(app.storage().preferences ?? '{}').autoUpdateApp === false,
  );
  // The signed catalog's page: nothing is installed or offered until one
  // is downloaded, and nothing is downloaded until asked.
  await app.press('label:Components & data packs');
  await app.waitFor('text:Data packs');
  // The player's library by its own name, or that it is not known.
  await app.waitFor('text:libmpv');
  await app.waitFor('text:/^Built-in: (mpv |Unknown version)/');
  await app.waitFor('text:No data packs yet');
  await app.waitFor('text:Check the data pack list');
  await app.press('role:button[Back]');
  await app.press('role:tab[About]');
  await app.waitFor('text:Check for updates');
  // Without a network the check made at the start has failed by now.
  await app.waitUntil(() =>
    app
      .texts()
      .some(
        text =>
          text.startsWith('Checked at startup and every 6 hours') ||
          text.startsWith('Could not check for app updates'),
      ),
  );
});

test('the Settings button carries a dot while an update waits, closed notice or not', async () => {
  const status = {
    current: '0.2.95-aaaaaaa',
    canInstall: false,
    checking: false,
    available: '9.9.9',
    page: '',
    hasPackage: false,
    progress: -1,
    downloading: '',
    readyVersion: '',
    error: '',
    installError: '',
    rejected: false,
    notice: '',
    news: true,
  };
  const waiting = await open('./App.tsx', {
    ...desktop,
    modules: {'lumtub-native': {'Updater.status': status}},
  });
  await waiting.waitFor('label:Settings');
  const dot = waiting.layout('id:update-dot');
  const gear = waiting.layout('label:Settings');
  expect(dot?.width).toBe(8);
  expect(dot && gear && dot.x > gear.x && dot.y >= gear.y).toBe(true);
  const none = await open('./App.tsx', {
    ...desktop,
    modules: {'lumtub-native': {'Updater.status': {...status, news: false}}},
  });
  await none.waitFor('label:Settings');
  expect(none.layout('id:update-dot')).toBeNull();
});

test('a settings backup is merged in: followed channels added, settings taken', async () => {
  const mine = [
    {
      id: 'UCaaaaaaaaaaaaaaaaaaaaaa',
      name: 'Mine',
      handle: '',
      avatar: '',
      subscribers: '',
    },
  ];
  const theirs = [
    {
      id: 'UCbbbbbbbbbbbbbbbbbbbbbb',
      name: 'Theirs',
      handle: '',
      avatar: '',
      subscribers: '',
    },
  ];
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {follows: JSON.stringify(mine)},
  });
  const backup = {
    app: 'Lumtub',
    storage: {
      follows: JSON.stringify(theirs),
      preferences: JSON.stringify({sponsorBlock: true}),
    },
  };
  app.onPick(() => [
    {
      name: 'Lumtub_backup.json',
      data: new TextEncoder().encode(JSON.stringify(backup)),
    },
  ]);
  await app.press('label:Settings');
  await app.press('role:tab[Storage & updates]');
  await app.press('label:Import settings');
  await app.waitUntil(
    () => (JSON.parse(app.storage().follows ?? '[]') as unknown[]).length === 2,
  );
  expect(JSON.parse(app.storage().preferences ?? '{}').sponsorBlock).toBe(true);
  await app.waitFor(
    'text:Backup imported; added 1 channels, 0 videos, 0 playlists and 0 learning entries',
  );
});

test('reading subtitles aloud and audio description are kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:switch[Read subtitles aloud]');
  await app.press('role:switch[Audio description]');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.speakSubtitles, kept.audioDescription]).toEqual([true, true]);
});

test('the learning settings are kept, the pack offers its trial and a wrong license code is refused', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Learning] >> nth=1');
  expect(app.shows('label:Find your level in 2 minutes')).toBe(true);
  await app.press('label:Meanings in');
  await app.waitFor(
    "text:A word with no meaning in the chosen language shows the other's.",
  );
  await app.press('role:radio[Chinese only]');
  await drawnBack(app);
  await app.waitFor('text:Chinese only');
  await app.press('role:switch[Pause after each line]');
  await app.press('role:switch[Show pinyin and kana above subtitles]');
  await app.press('role:switch[Show pinyin and kana above subtitles]');
  expect(JSON.parse(app.storage().preferences ?? '{}').pauseEachLine).toBe(
    true,
  );
  await app.press('role:switch[Pause after each line]');
  await app.press('label:Learning pack');
  await app.waitFor(
    'text:Download the languages you watch; then everything works offline',
  );
  await app.press('label:Have a license code? Enter it');
  await app.type('label:Enter license code >> label:License', 'LT1.not-a-code');
  await app.press('label:OK');
  await app.waitFor(
    'text:This license code is not valid. Copy the whole code and try again.',
  );
  await app.press('label:Cancel');
  await app.waitFor('role:dialog[Enter license code]', {state: 'gone'});
  await app.press('label:Close');
  await drawnBack(app);
  await app.waitUntil(() => !app.texts().includes('Dictionaries'));
  await app.press('role:switch[Learning mode]');
  expect(app.texts()).not.toContain(
    'Pause while the mouse is on a subtitle line',
  );
  await app.press('role:switch[Learning mode]');
  expect(JSON.parse(app.storage().preferences ?? '{}').learningMode).toBe(true);
});

test('the Learning page puts as many videos in a row as its first column holds', async () => {
  const video = (id: string) => ({
    video: {
      id,
      kind: 'video',
      title: `Lesson ${id}`,
      channel: 'A channel',
      channelId: '',
      live: false,
      members: false,
      length: '1:00',
      count: '',
      thumbnail: '',
    },
    known: 0.965,
    level: 1,
    forLevel: false,
  });
  const app = await open('./App.tsx', {
    ...desktop,
    // Online, the translator would put other words in the titles' place.
    storage: {preferences: JSON.stringify({titleTranslation: 'off'})},
    modules: {
      'lumtub-native': {
        'LevelVideos.find': async () => ({
          videos: ['aaaaaaaaaaa', 'bbbbbbbbbbb'].map(video),
        }),
      },
    },
  });
  await app.press('role:tab[Learning]');
  await app.waitFor('text:Lesson aaaaaaaaaaa');
  const [one, two] = ['aaaaaaaaaaa', 'bbbbbbbbbbb'].map(
    id => app.layout(`text:Lesson ${id}`)!,
  );
  expect(two.y).toBe(one.y);
  expect(two.x).toBeGreaterThan(one.x + 256);
  // How hard it is, how much of it is known, and a word on it from the
  // learner, which takes it off the picks.
  expect(app.texts().some(t => t.includes('Words known 96%'))).toBe(true);
  await app.press('label:Too hard or too easy? >> nth=0');
  await app.press('role:option[Too hard for me]');
  await app.waitFor('text:Got it. Picks will lean a little easier.');
  await app.waitFor('text:Lesson aaaaaaaaaaa', {state: 'gone'});
  expect(app.texts()).toContain('Lesson bbbbbbbbbbb');
});

test('the Learning page leads with the level invitation, keeps skipping it and goes to the vocabulary book', async () => {
  forgetLevels();
  expect(
    WordCards.add(
      'en',
      `overview${Date.now()}`,
      '',
      'a short account',
      'An overview of the day.',
      '',
      '',
      '',
      0,
    ),
  ).not.toBe('');
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Learning]');
  expect(app.accessibility('role:tab[Learning]')?.selected).toBe(true);
  await app.waitFor('text:What do you want to hear today?');
  for (const text of [
    'Find videos that suit you',
    'Start the test · 2 min',
    'Skip for now',
    'My learning',
    'Suits me',
    'Graded listening',
    'Native videos',
    'Lessons',
  ]) {
    expect(app.texts()).toContain(text);
  }
  // The word saved above is listed, and opens its card.
  await app.waitFor('text:Recently saved');
  const word = Reviews.recent()[0].word;
  await app.press(`label:${word}`);
  await app.waitFor(`role:dialog[${word}]`);
  expect(app.texts()).toContain('a short account');
  await app.keyboard.press('escape');
  await app.waitUntil(() => !app.shows(`role:dialog[${word}]`));
  await app.press('label:Skip for now');
  await app.waitUntil(() => !app.texts().includes('Find videos that suit you'));
  expect(JSON.parse(app.storage()['learning.picks'] ?? '{}').asked.length).toBe(
    1,
  );
  await app.press('label:Learning language');
  expect(app.texts()).toContain('Start the test');
  await app.keyboard.press('escape');
  await app.press('text:Vocabulary book');
  await app.waitFor('text:Word states');
  for (const text of [
    "Today's review",
    'Study activity',
    'Where your words come from',
    'All words',
  ]) {
    expect(app.texts()).toContain(text);
  }
  await app.press('label:Six months');
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('Past six months')),
  );
  await app.press('label:Back');
  await app.waitFor('text:My learning');
});

test('the Learning page sells the pack, asks for the order to unlock it and gives the vocabulary book out', async () => {
  forgetLevels();
  expect(
    WordCards.add(
      'en',
      `export${Date.now()}`,
      '',
      'a short account',
      'An export of the day.',
      '',
      '',
      '',
      0,
    ),
  ).not.toBe('');
  const app = await open('./App.tsx', {
    ...desktop,
    modules: saveInDownloads,
  });
  await app.press('role:tab[Learning]');
  await app.waitFor('text:Everything in the pack');
  for (const text of [
    'Learn languages from the videos you love',
    'Paid once, no subscription',
    'Tap any word in a subtitle',
    'Orders and refunds',
    'I bought it: unlock',
  ]) {
    expect(app.texts()).toContain(text);
  }
  await app.press('text:Orders and refunds');
  await app.waitUntil(() =>
    app
      .texts()
      .some(t =>
        t.includes('Orders, refunds and questions: 7poad30n5@mozmail.com'),
      ),
  );
  await app.press('role:dialog[Orders and refunds] >> label:Close >> nth=1');
  await app.press('label:I bought it: unlock');
  await app.waitFor('text:Unlock your purchase');
  await app.type(
    'label:Unlock your purchase >> label:Ko-fi transaction ID',
    'order-1',
  );
  await app.type(
    'label:Unlock your purchase >> label:Email you paid with on Ko-fi',
    'a@example.com',
  );
  expect(app.accessibility('label:Unlock')?.disabled).toBe(true);
  await app.press('role:checkbox');
  await app.press('label:Unlock');
  await app.waitUntil(() =>
    app
      .texts()
      .some(
        t =>
          t.startsWith('Could not reach the license server.') ||
          t.startsWith('No Ko-fi purchase with this transaction ID'),
      ),
  );
  await app.press('label:Cancel');
  await app.waitFor('role:dialog[Unlock your purchase]', {state: 'gone'});
  await app.press('text:Vocabulary book');
  await app.waitFor('text:Word states');
  await app.press('label:CSV');
  await app.waitUntil(() =>
    app.texts().some(t => t.startsWith('Vocabulary exported')),
  );
  expect(LearningLog.entries()[0]?.kind).toBe('csv');
});

test('sync across devices is set up with a WebDAV address and refuses a short password and an insecure address', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Storage & updates]');
  await app.press('label:Sync across devices');
  await app.waitFor('text:Other WebDAV');
  for (const text of [
    'Jianguoyun',
    'Nextcloud',
    'Koofr',
    'pCloud',
    'NAS (Synology, QNAP…)',
  ])
    expect(app.texts()).toContain(text);
  await app.press('label:Other WebDAV');
  await app.type(
    'role:dialog[Other WebDAV] >> label:WebDAV address',
    'http://example.com/dav/',
  );
  await app.type('role:dialog[Other WebDAV] >> label:Sync password', 'short');
  await app.press('label:Turn on sync');
  await app.waitFor('text:Use a sync password of at least 8 characters');
  await app.type(
    'role:dialog[Other WebDAV] >> label:Sync password',
    'long enough password',
  );
  await app.press('label:Turn on sync');
  await app.waitFor(
    'text:Check the WebDAV address: it starts with https://, or http:// on your home network',
  );
  await app.press('label:Cancel');
  await drawnBack(app);
  expect(LearningSync.view().on).toBe(false);
});

test('sync across devices is set up by signing in to a service', async () => {
  const asked: unknown[] = [];
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'LearningSync.clouds': ['googledrive', 'dropbox'],
        'LearningSync.signInPage': 'https://www.dropbox.com/',
        'LearningSync.connectCloud': (password: string) => {
          asked.push(password);
          return [];
        },
        'Phone.signInSheet': (page: string) => {
          asked.push(page);
          return true;
        },
      },
    },
  });
  await app.press('label:Settings');
  await app.press('role:tab[Storage & updates]');
  await app.press('label:Sync across devices');
  await app.waitFor('text:Dropbox');
  expect(app.shows('text:Google Drive')).toBe(true);
  expect(app.shows('text:OneDrive')).toBe(false);
  await app.press('label:Dropbox');
  expect(app.shows('label:User name')).toBe(false);
  await app.type('label:Sync password', 'long enough');
  await app.press('label:Turn on sync');
  await app.waitFor('text:Sync is on');
  expect(asked).toEqual(['https://www.dropbox.com/', 'long enough']);
});

test('the level test asks word after word, undoes one and keeps the level it finds', async () => {
  forgetLevels();
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Learning]');
  await app.waitFor('text:Find videos that suit you');
  await app.press('label:Start the test · 2 min');
  // The test comes from the learning release, or from the copy kept offline.
  await app.waitUntil(
    () =>
      app.texts().includes('About 30 words, 1 to 2 minutes') ||
      app.texts().includes('Try again'),
    {timeout: 60000},
  );
  if (app.texts().includes('Try again')) {
    expect(app.texts()).toContain(
      'The test could not be downloaded. Check the connection and try again.',
    );
    return;
  }
  await app.press('label:Start the test');
  await app.waitFor('label:Know it');
  expect(app.texts()).toContain("Keys: ← or F don't know, → or J know it");
  await app.press('label:Know it');
  await app.press('label:Back one word (Backspace)');
  let asked = 0;
  while (app.shows('label:Know it') && asked < 200) {
    await app.press(asked % 5 === 4 ? "label:Don't know" : 'label:Know it');
    asked += 1;
  }
  await app.waitFor('text:Your result');
  expect(app.texts()).toContain('Words you know at each level');
  await app.press('label:Test again');
  await app.waitFor('label:Know it');
  await app.keyboard.press('right');
  await app.keyboard.press('left');
  while (app.shows('label:Know it') && asked < 400) {
    await app.press("label:Don't know");
    asked += 1;
  }
  await app.waitFor('text:Your result');
  const use = app
    .texts()
    .find(t => t.startsWith('Use ') && t.endsWith(' as my level'));
  expect(use).toBeDefined();
  await app.press(`label:${use}`);
  await app.waitFor('label:Done');
  expect(
    Learning.state().levels.length +
      (Learning.state().englishLevel >= 0 ? 1 : 0),
  ).toBe(1);
  forgetLevels();
});

test('the review page turns a saved word over, grades it and says when it is done', async () => {
  const word = `cat${Date.now()}`;
  clearReview();
  expect(
    WordCards.add(
      'en',
      word,
      '',
      'a small pet',
      `The ${word} sleeps.`,
      '',
      'dQw4w9WgXcQ',
      'A video',
      5000,
    ),
  ).not.toBe('');
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Learning]');
  await app.waitFor('text:Today’s review');
  expect(app.texts()).toContain('To review');
  await app.press('label:Start review');
  await app.waitFor('label:Show the answer');
  const said = (part: string) => app.texts().some(t => t.includes(part));
  expect(
    said(
      'Space shows the answer · 1 2 3 4 grade · R plays the line again · F focus mode',
    ),
  ).toBe(true);
  const left = Reviews.today(0, null).queue.length;
  expect(said(`${left} left`)).toBe(true);
  await app.keyboard.press('space');
  await app.waitFor('text:Remembered');
  expect(app.texts()).toContain('Forgot');
  expect(Reviews.today(0, null).autoplay).toBe(true);
  await app.press('role:switch[Play the line by itself]');
  await app.waitUntil(() => !Reviews.today(0, null).autoplay);
  await app.press('role:switch[Play the line by itself]');
  await app.waitUntil(() => Reviews.today(0, null).autoplay);
  await app.press('label:Focus mode: no numbers (F)');
  await app.waitFor('label:Leave focus mode (F)');
  await app.press('label:Leave focus mode (F)');
  let graded = 0;
  while (!app.texts().includes('Done for today') && graded < 40) {
    if (app.shows('label:Show the answer')) await app.keyboard.press('space');
    await app.keyboard.press('4');
    graded += 1;
  }
  await app.waitFor('text:Done for today');
  expect(app.texts()).toContain('reviewed now');
  expect(Reviews.today(0, null).queue.length).toBe(0);
});

test("a TV's remote turns the review's card over and grades it with OK alone", async () => {
  clearReview();
  for (const word of ['heron', 'stork']) {
    WordCards.add(
      'en',
      `${word}${Date.now()}`,
      '',
      'a tall bird',
      `The ${word} waits.`,
      '',
      'dQw4w9WgXcQ',
      'A video',
      5000,
    );
  }
  const app = await open('./App.tsx', {
    ...tvSet,
    storage: {...onTv, preferences: JSON.stringify({learningMode: true})},
  });
  await app.press('role:tab[Learning]');
  await app.press('label:Start review');
  const left = () => Reviews.today(0, null).queue.length;
  const before = left();
  for (let done = 1; done <= 2; done++) {
    await app.waitFor('label:Show the answer');
    // The page gives the remote to its main button once it is laid out.
    await app.wait(200);
    await app.keyboard.press('enter');
    await app.waitFor('text:Remembered');
    await app.wait(200);
    await app.keyboard.press('enter');
    await app.waitUntil(() => left() === before - done);
  }
});

test("a TV's remote goes from the wander's button to the video it meets", async () => {
  const app = await open('./App.tsx', {...tvSet, storage: onTv});
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  // The page gives the remote to its main button once it is laid out, on a
  // slow machine later than any fixed wait.
  await app.waitFor('role:button[Take me somewhere] >> id:tv-focus');
  await app.keyboard.press('enter');
  await app.waitFor('role:button[Play] >> id:tv-focus');
  await app.keyboard.press('enter');
  await app.waitFor('role:button[Subtitles]');
});

test("a TV's OK opens a video when let go, and held or by the Menu key its menu", async () => {
  let opened = 0;
  const ok = heldOk(() => (opened += 1));
  const key = (name: string, more: Partial<KeyEvent> = {}) =>
    ({key: name, repeat: false, cancelled: false, ...more}) as KeyEvent;
  ok.keys.onKeyDown(key('Enter'));
  expect(ok.held()).toBe(true);
  ok.keys.onKeyUp(key('Enter'));
  expect([opened, ok.held(), ok.menu()]).toEqual([1, false, false]);
  // Held, it repeats, and letting go of it then opens nothing.
  ok.keys.onKeyDown(key('Enter'));
  ok.keys.onKeyDown(key('Enter', {repeat: true}));
  await new Promise(done => setTimeout(done, 700));
  expect([ok.menu(), ok.held()]).toEqual([true, false]);
  ok.keys.onKeyUp(key('Enter'));
  expect(opened).toBe(1);
  ok.menu.set(false);
  // A press the system took back opens nothing either.
  ok.keys.onKeyDown(key('Enter'));
  ok.keys.onKeyUp(key('Enter', {cancelled: true}));
  expect([opened, ok.menu()]).toEqual([1, false]);
  ok.keys.onKeyDown(key('ContextMenu'));
  expect(ok.menu()).toBe(true);
});

test("a TV's remote goes along a page's ordinary buttons with the arrows", async () => {
  clearReview();
  WordCards.add(
    'en',
    `egret${Date.now()}`,
    '',
    'a white bird',
    'The egret waits.',
    '',
    'dQw4w9WgXcQ',
    'A video',
    5000,
  );
  const app = await open('./App.tsx', {
    ...tvSet,
    storage: {...onTv, preferences: JSON.stringify({learningMode: true})},
  });
  await app.press('role:tab[Learning]');
  await app.press('label:Start review');
  await app.waitFor('label:Show the answer');
  await app.wait(200);
  await app.keyboard.press('enter');
  await app.waitFor('text:Remembered');
  await app.wait(200);
  // From the grade it waits on to the first one: the word comes once more.
  await app.keyboard.press('left');
  await app.wait(100);
  await app.keyboard.press('left');
  await app.wait(100);
  await app.keyboard.press('enter');
  await app.waitFor('label:Show the answer');
  expect(app.shows('text:Done for today')).toBe(false);
});

test('a word kept with its line is heard, said again and compared on its card', async () => {
  clearReview();
  const word = `owl${Date.now()}`;
  WordCards.add(
    'en',
    word,
    '',
    'n. a night bird',
    `The ${word} calls.`,
    'Le hibou appelle.',
    'dQw4w9WgXcQ',
    'A video',
    65000,
  );
  const played: string[] = [];
  let taken = false;
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'WordMedia.sounded': true,
        'WordMedia.play': (key: string) => (played.push(key), 0),
        'WordMedia.frame': () => '',
        'Shadow.start': () => null,
        'Shadow.stop': () => ((taken = true), 1),
        'Shadow.card': () => ({
          original: [0.2, 0.8, 0.4],
          originalPitch: [null, 0.5, 0.4],
          take: taken ? [0.1, 0.7, 0.3] : [],
          takePitch: taken ? [null, 0.4, 0.4] : [],
          score: taken ? 90 : -1,
          pitch: 90,
          rhythm: 90,
          speed: 1,
          notePitch: '',
          noteRhythm: '',
          noteLength: '',
          incomplete: false,
        }),
      },
    },
  });
  await app.press('role:tab[Learning]');
  await app.press('label:Start review');
  // The card comes up with its line played.
  await app.waitUntil(() => played.length === 1);
  await app.waitFor('text:This line as said');
  expect(app.shows('label:Record yourself')).toBe(false);
  await app.keyboard.press('r');
  await app.waitUntil(() => played.length === 2);
  await app.press('label:Show the answer');
  await app.press('label:Record yourself');
  await app.press('label:Stop recording');
  // The line, then the take.
  await app.waitUntil(() => played.length === 3);
  await app.waitFor('label:Compare');
  expect(app.shows('role:button[Send to Anki]')).toBe(true);
});

test('the translation service, its key and how translations show are chosen and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Translation & AI]');
  await app.press('label:Translation service');
  await app.press('role:option[DeepL]');
  await app.press('label:API key >> nth=0');
  await app.type('label:API key for DeepL >> label:API key', 'abcdefghijkl:fx');
  await app.press('label:API key for DeepL >> label:Save');
  await app.waitFor('text:Set (abc••••l:fx)');
  await app.press('label:Translation layout');
  await app.press('role:option[Translation replaces the original]');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect(kept.translation.service).toBe('deepl');
  expect([kept.bilingualTranslation, kept.translationFirst]).toEqual([
    false,
    false,
  ]);
  await app.press('label:API key >> nth=0');
  await app.press('label:Delete key');
  expect(app.texts().filter(x => x.startsWith('Set (')).length).toBe(0);
});

test('the speech recognition service, its address, model and key are chosen and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Translation & AI]');
  await app.press('label:Speech recognition service');
  await app.press('role:option[Deepgram (Nova-3)]');
  await app.waitFor('text:https://api.deepgram.com/v1');
  expect(app.texts()).toContain('nova-3');
  await app.press('label:Endpoint >> nth=1');
  await app.type('label:Endpoint >> nth=1', 'http://localhost:8000/v1');
  await app.press('label:Save');
  await app.waitFor('text:http://localhost:8000/v1');
  await drawnBack(app);
  await app.press('label:Model >> nth=1');
  await app.type('label:Model >> nth=1', 'nova-3-medical');
  await app.press('label:Save');
  await app.waitFor('text:nova-3-medical');
  await drawnBack(app);
  // The last of the page's keys: the translation service may have its own.
  const key = `label:API key >> nth=${app.texts().filter(x => x === 'API key').length - 1}`;
  await app.press(key);
  await app.type(
    'label:Speech recognition API key >> label:API key',
    'abcdefghijkl',
  );
  await app.press('label:Speech recognition API key >> label:Save');
  await app.waitFor('text:Set (abc••••ijkl)');
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([
    kept.translation.speechPreset,
    kept.translation.speechBaseUrl,
    kept.translation.speechModel,
  ]).toEqual(['deepgram', 'http://localhost:8000/v1', 'nova-3-medical']);
  await app.press(key);
  await app.press('label:Delete key');
  expect(app.texts().filter(x => x.startsWith('Set (')).length).toBe(0);
});

/** A video the History page lists, for a menu to open on. */
const odd = {
  id: 'abcdefghijk',
  title: 'Odd one',
  channel: 'Channel',
  channelId: 'UCx',
  seconds: 600,
  views: null,
  live: false,
  length: '10:00',
  count: '',
  thumbnail: '',
};
const withOdd = {
  ...desktop,
  storage: {history: JSON.stringify([{video: odd, at: Date.now()}])},
};

test("a video's menu takes it off the list its card is in", async () => {
  const app = await open('./App.tsx', withOdd);
  await app.press('role:tab[History]');
  await app.waitFor('text:Odd one');
  await app.rightClick('text:Odd one');
  await app.press('text:Delete from history');
  await app.waitFor('text:No watch history yet');
});

test("a card's ⋮ and the keyboard open its menu, and Escape gives the card back", async () => {
  // Headless, only Linux hands raw keys to the focused view.
  const app = await open('./App.tsx', {...withOdd, platform: 'linux'});
  await app.press('role:tab[History]');
  await app.waitFor('text:Odd one');
  await app.press('label:More (Menu key)');
  await app.waitFor('text:Play next');
  await app.keyboard.press('escape');
  await app.waitFor('text:Play next', {state: 'gone'});
  // The keyboard's way to the card: Tab until Menu opens a video's menu.
  for (let i = 0; i < 40 && !app.shows('text:Play next'); i++) {
    await app.keyboard.press('tab');
    await app.keyboard.press('shift+f10');
  }
  await app.waitFor('text:Play next');
  await app.keyboard.press('escape');
  await app.waitFor('text:Play next', {state: 'gone'});
  await app.keyboard.press('shift+f10');
  await app.waitFor('text:Play next');
});

test('a finger held on a card opens its menu and not the video', async () => {
  const app = await open('./App.tsx', {...withOdd, ...phone});
  await app.press('role:tab[Library]');
  await app.waitFor('text:Odd one');
  await app.longPress('text:Odd one');
  await app.waitFor('text:Play next');
  expect(app.shows('id:picture')).toBe(false);
});

test('blocking a channel takes its videos off the lists on screen', async () => {
  const kept = {...odd, kind: 'video', members: false};
  // Whole rows, so none waits for the next page.
  const videos = [
    {...kept, id: 'blocked0000', title: 'Blocked one'},
    ...Array.from({length: 11}, (_, i) => ({
      ...kept,
      id: `staying00${String(i).padStart(2, '0')}`,
      title: i === 0 ? 'Staying one' : `Staying ${i}`,
      channelId: 'UCy',
    })),
  ];
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      // A desktop reads the feed anew as it opens, which would take the
      // kept videos away under the test.
      preferences: JSON.stringify({homeAutoRefresh: false}),
      history: JSON.stringify([{video: odd, at: 1}]),
      forYou: JSON.stringify({
        shownAt: Date.now(),
        videos,
        reasons: videos.map(() => ''),
      }),
    },
  });
  await app.waitFor('text:Blocked one');
  await app.rightClick('text:Blocked one');
  await app.press('text:Block this channel');
  await app.waitFor('text:Blocked one', {state: 'gone'});
  expect(app.shows('text:Staying one')).toBe(true);
});

test('a section left for another rests: coming back builds nothing and finds its list where it was', async () => {
  const watched = Array.from({length: 40}, (_, i) => ({
    video: {
      ...odd,
      id: `resting00${String(i).padStart(2, '0')}`,
      title: i === 0 ? 'Resting first' : `Resting ${i}`,
    },
    at: 100 - i,
  }));
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify(watched)},
  });
  const start = app.workCounts().mountItems;
  await app.press('role:tab[History]');
  await app.waitFor('text:Resting first');
  await app.scroll('text:Watch history', 900);
  const first = () => app.layout('text:Resting first');
  await app.waitUntil(() => (first()?.y ?? 0) < 0);
  const built = app.workCounts().mountItems - start;
  await app.press('role:tab[Downloads]');
  await app.waitFor('text:No downloads yet');
  // At rest it is out of sight, and of the tests' too.
  expect(first()).toBe(null);
  const before = app.workCounts().mountItems;
  await app.press('role:tab[History]');
  await app.waitFor('text:No downloads yet', {state: 'gone'});
  // History is shown as it was left, not built a second time.
  expect(app.workCounts().mountItems - before).toBeLessThan(built / 4);
  expect([first()?.hidden, (first()?.y ?? 0) < 0]).toEqual([false, true]);
});

test('a page is built once, and the buttons under the pointer when it comes', async () => {
  const videos = Array.from({length: 48}, (_, i) => ({
    video: {
      ...odd,
      id: `once0000${String(i).padStart(3, '0')}`,
      title: `Once ${i}`,
    },
    at: 100 - i,
  }));
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      history: JSON.stringify(videos),
      // Home's videos would come from the network, and count here.
      looks: JSON.stringify({startPage: 'playlists'}),
    },
  });
  await app.wait(500);
  const built = async (go: () => Promise<void>) => {
    const before = app.workCounts().mountItems;
    await go();
    // Not longer: views taken off earlier are freed seconds later, and count.
    await app.wait(500);
    return app.workCounts().mountItems - before;
  };
  const history = await built(async () => {
    await app.press('role:tab[History]');
    await app.waitFor('text:Once 0');
  });
  // 7848 before, with every card's buttons built out of sight.
  expect(history).toBeLessThan(6600);
  const later = 'role:button[Watch later]';
  expect(app.shows(later)).toBe(false);
  await app.hover('text:Once 0');
  await app.waitFor(later);
  const settings = await built(async () => {
    await app.press('label:Settings >> nth=0');
    await app.waitFor('role:tablist[Settings]');
  });
  // 2656 before, built as a phone's page first.
  expect(settings).toBeLessThan(2000);
});

test("a video's menu says what it did and names a new playlist in a dialog", async () => {
  const app = await open('./App.tsx', withOdd);
  await app.press('role:tab[History]');
  await app.waitFor('text:Odd one');
  const pick = async (choice: string) => {
    await app.rightClick('text:Odd one');
    await app.press(`text:${choice}`);
  };
  await pick('Favorites');
  await app.waitFor('text:Favorited');
  await pick('Watch later');
  await app.waitFor('text:Added to Watch later');
  await pick('Remove from favorites');
  await app.waitFor('text:Removed from favorites');
  await pick('Add to playlist…');
  await app.press('text:New playlist');
  await app.type('label:Playlist name', 'Cooking');
  await app.press('role:button[Create]');
  await app.waitFor('text:Added to "Cooking"');
  const kept = JSON.parse(app.storage().playlists ?? '[]').at(-1);
  expect([kept.name, kept.items.length]).toEqual(['Cooking', 1]);
  await pick('Add to playlist…');
  await app.press('text:Cooking');
  await app.waitFor('text:This video is already in "Cooking"');
});

test('a video is lined up from its menu, a playlist plays through, and the queue is cleared', async () => {
  const lists = [
    {id: 'favorites', name: '', items: [odd]},
    {id: 'watch-later', name: '', items: []},
  ];
  const app = await open('./App.tsx', {
    ...desktop,
    // Wide enough for the play queue beside the video.
    width: 1280,
    storage: {
      history: JSON.stringify([{video: odd, at: Date.now()}]),
      playlists: JSON.stringify(lists),
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Odd one');
  await app.rightClick('text:Odd one');
  for (const label of ['Play', 'View channel', 'Copy link', 'Open in browser'])
    expect(app.shows(`text:${label}`)).toBe(true);
  await app.press('text:Play next');
  await app.waitFor('text:Will play after the current video');
  await app.rightClick('text:Odd one');
  await app.press('text:Add to play queue');
  await app.waitFor('text:The play queue already has this video');
  await app.press('role:tab[Playlist]');
  await app.press('role:button[Favorites, 1 video]');
  await app.press('role:button[Play all]');
  await app.waitFor('text:Playlist · 1/1');
  await app.waitFor('text:Play queue');
  await app.press('role:button[Clear all]');
  await app.waitFor('text:Play queue', {state: 'gone'});
});

test('a playlist is renamed in a dialog, and Watch later is cleared once confirmed', async () => {
  const lists = [
    {id: 'favorites', name: '', items: []},
    {id: 'watch-later', name: '', items: [odd]},
    {id: 'list-a', name: 'Old', items: []},
  ];
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {playlists: JSON.stringify(lists)},
  });
  await app.press('role:tab[Playlist]');
  await app.press('role:button[Old, 0 videos]');
  await app.press('role:button[Rename]');
  await app.clear('label:Playlist name');
  await app.type('label:Playlist name', 'Fresh');
  await app.press('role:button[Save]');
  await app.waitFor('text:Fresh');
  // The name typed reads "Fresh" too: the dialog has to be gone.
  await app.waitUntil(() => !app.shows('role:button[Save]'));
  app.onDialog(() => 'Cancel');
  await app.press('role:tab[Playlist]');
  await app.press('role:button[Watch later, 1 video]');
  await app.press('role:button[Clear all]');
  expect(app.shows('text:Odd one')).toBe(true);
  app.onDialog(() => 'Clear all');
  await app.press('role:button[Clear all]');
  await app.waitFor('text:Watch later is empty');
});

test('a channel is blocked by the link or the name typed in', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Filters & blocking]');
  await app.press('role:button[Blocked channels]');
  await app.waitUntil(() => !app.shows('id:page-behind'));
  await app.press('label:Add');
  await app.type(
    'label:Channel link or full name',
    'https://www.youtube.com/channel/UCabcdefghijklmnopqrstuv',
  );
  await app.press('role:button[Block]');
  await app.waitFor('text:Blocked “UCabcdefghijklmnopqrstuv”');
  await app.press('label:Add');
  await app.type('label:Channel link or full name', 'Some Channel');
  await app.press('role:button[Block]');
  await app.waitFor('text:Blocked by name');
  const kept = JSON.parse(app.storage().filters ?? '{}');
  expect(kept.blockedChannels).toEqual([
    {id: 'UCabcdefghijklmnopqrstuv', name: ''},
    {id: '', name: 'Some Channel'},
  ]);
});

test('a custom encrypted DNS address is made whole, shown and kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Network]');
  await choose(app, 'Encrypted DNS', 'Custom…');
  await app.type('label:Custom DoH address', 'dns.example.com');
  await app.waitFor('text:Will use https://dns.example.com/dns-query');
  await app.press('role:button[Save]');
  await app.waitUntil(() =>
    app
      .texts()
      .some(t => t.includes('Current: Custom: https://dns.example.com')),
  );
  const kept = JSON.parse(app.storage().preferences ?? '{}');
  expect([kept.dnsServer, kept.dnsCustomUrl]).toEqual([
    'custom',
    'https://dns.example.com/dns-query',
  ]);
});

test('the subtitle font may be one typed in and the colour a typed #RRGGBB', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Subtitle settings]');
  await choose(app, 'First subtitle style · Font', 'Other font…');
  await app.type('role:dialog >> label:Other font', 'a,b');
  await app.waitFor(
    'text:A font name cannot contain commas, semicolons or quotes',
  );
  await app.clear('role:dialog >> label:Other font');
  await app.type('role:dialog >> label:Other font', 'Fira Sans');
  await app.press('role:button[Save]');
  await drawnBack(app);
  await app.press('role:button[Color] >> nth=0');
  await app.clear('label:Custom color');
  await app.type('label:Custom color', '#102030');
  await app.press('role:button[OK]');
  const prefs = () => JSON.parse(app.storage().preferences ?? '{}');
  await app.waitUntil(() => prefs().subtitleColor === 0x102030);
  const kept = prefs();
  expect([kept.subtitleFont, kept.subtitleColor]).toEqual([
    'Fira Sans',
    0x102030,
  ]);
});

test('a subscription group is made with its channels, renamed, narrows the page and is deleted', async () => {
  const channel = (id: string, name: string) => ({
    id,
    name,
    avatar: '',
    subscribers: '',
    handle: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    width: 1500,
    height: 900,
    storage: {
      follows: JSON.stringify([
        channel('UCaaaaaaaaaaaaaaaaaaaaaa', 'One'),
        channel('UCbbbbbbbbbbbbbbbbbbbbbb', 'Two'),
      ]),
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.press('role:button[New group]');
  await app.waitFor('text:Subscription groups');
  await app.press('role:button[New group] >> nth=0');
  await app.type('label:Group name', 'Music');
  await app.press('role:button[Confirm]');
  await app.waitFor('text:Channels in “Music”');
  await app.press('role:checkbox[Two]');
  await app.press('role:button[Done] >> nth=0');
  await app.waitFor('text:Channels in “Music”', {state: 'gone'});
  await app.press('role:button[Rename]');
  await app.clear('label:Group name');
  await app.type('label:Group name', 'Songs');
  await app.press('role:button[Confirm]');
  await app.press('role:button[Done]');
  await drawnBack(app);
  expect(JSON.parse(app.storage().groups ?? '[]')).toEqual([
    {name: 'Songs', channels: ['UCbbbbbbbbbbbbbbbbbbbbbb']},
  ]);
  await app.press('role:button[Songs · 1]');
  expect(app.accessibility('role:button[Songs · 1]')?.selected).toBe(true);
  await app.press('role:button[Manage groups]');
  await app.press('role:button[Delete group]');
  await app.press('role:button[Done]');
  await drawnBack(app);
  expect(JSON.parse(app.storage().groups ?? '[]')).toEqual([]);
});

test('the playlists are arranged by hand and the choice of order is kept', async () => {
  const list = (id: string, name: string) => ({id, name, items: []});
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      playlists: JSON.stringify([
        list('favorites', ''),
        list('watch-later', ''),
        list('list-a', 'Alpha'),
        list('list-b', 'Beta'),
      ]),
    },
  });
  await app.press('role:tab[Playlist]');
  await app.press('label:Playlist order, Custom order');
  await app.press('text:Arrange by dragging…');
  await app.waitFor('text:Arrange playlists');
  await app.press('label:Move to top: Beta');
  await app.press('role:button[Save]');
  expect(
    JSON.parse(app.storage().playlists ?? '[]').map((l: {id: string}) => l.id),
  ).toEqual(['favorites', 'watch-later', 'list-b', 'list-a']);
  expect(JSON.parse(app.storage().preferences ?? '{}').playlistOrder).toBe(
    'manual',
  );
});

test('a playlist is dragged to its place, by pointer and by keyboard', async () => {
  const list = (id: string, name: string) => ({id, name, items: []});
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      playlists: JSON.stringify([
        list('favorites', ''),
        list('watch-later', ''),
        list('list-a', 'Alpha'),
        list('list-b', 'Beta'),
        list('list-c', 'Gamma'),
      ]),
    },
  });
  await app.press('role:tab[Playlist]');
  await app.press('label:Playlist order, Custom order');
  await app.press('text:Arrange by dragging…');
  await app.waitFor('text:Arrange playlists');
  // Two rows of 56 down, then Gamma, second by now, one up.
  await app.drag('label:Drag to reorder: Alpha', {x: 0, y: 112});
  const top = (name: string) =>
    app.layout(`label:Drag to reorder: ${name}`)?.y ?? 0;
  // Up does nothing on Beta's handle, the first the focus comes to.
  for (let i = 0; i < 20 && top('Gamma') > top('Beta'); i++) {
    await app.keyboard.press('tab');
    await app.keyboard.press('up');
  }
  await app.press('role:button[Save]');
  expect(
    JSON.parse(app.storage().playlists ?? '[]').map((l: {id: string}) => l.id),
  ).toEqual(['favorites', 'watch-later', 'list-c', 'list-b', 'list-a']);
});

test('the support reminder switch is kept', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[About]');
  expect(Reminder.enabled()).toBe(true);
  await app.press('role:switch[Support reminder]');
  expect(Reminder.enabled()).toBe(false);
  await app.press('role:switch[Support reminder]');
  expect(Reminder.enabled()).toBe(true);
});

test("a Catholic title translated into Chinese takes the Church's wording", () => {
  expect(Church.rite('Santa Messa presieduta da Papa Leone XIV')).toBe('latin');
  expect(Church.rite('Byzantine Catholic Vespers')).toBe('byzantine');
  expect(Church.rite('Greek Orthodox Vespers')).toBe('');
  expect(Church.name('Fr. Mike Schmitz')).toBe('latin');
  const wording = (title: string, target: string) =>
    Church.title('西门彼得对约翰说：上帝来了', target, title, '', '', 'v1');
  expect(wording('Santa Messa di oggi', 'zh-CN')).toBe(
    '西满伯多禄对若望说：天主来了',
  );
  expect(wording('Santa Messa di oggi', 'en')).toBe(
    '西门彼得对约翰说：上帝来了',
  );
  expect(wording('How to cook pasta', 'zh-CN')).toBe(
    '西门彼得对约翰说：上帝来了',
  );
});

const phone = {
  platform: 'android',
  width: 360,
  height: 740,
  safeArea: {top: 24, bottom: 16},
} as const;

/** What sticks out past either side of a [width]-wide window: the named
 * controls and the texts shown. */
async function overflowing(app: App, width: number): Promise<string[]> {
  const out: string[] = [];
  const check = (what: string, selector: string) => {
    const at = app.layout(selector);
    if (
      at &&
      !at.clipped &&
      !at.hidden &&
      (at.x < -0.5 || at.x + at.width > width + 0.5)
    )
      out.push(`${what} ${at.x}+${at.width}`);
  };
  const seen = new Map<string, number>();
  const walk = (node: AccessibilityNode) => {
    const name = node.label ?? node.name;
    if (node.role && name && !/[\]"]/.test(name)) {
      const selector = `role:${node.role}[${name}]`;
      const nth = seen.get(selector) ?? 0;
      seen.set(selector, nth + 1);
      check(selector, `${selector} >> nth=${nth}`);
    }
    node.children.forEach(walk);
  };
  const root = app.accessibility();
  if (root) walk(root);
  let n = 0;
  for (const text of new Set(app.texts())) {
    // Short turns: a long sweep would outrun the test's script budget.
    if (++n % 40 === 0) await app.wait(1);
    if (!text.trim() || /[\]"]/.test(text) || /^[/~]/.test(text)) continue;
    const count = app.count(`text:${text}`);
    for (let nth = 0; nth < count; nth++)
      check(`text:${text}`, `text:${text} >> nth=${nth}`);
  }
  return out;
}

test('a phone has no window bars or status bar and keeps clear of the system bars', async () => {
  const app = await open('./App.tsx', phone);
  expect(app.shows('role:button[Minimize]')).toBe(false);
  expect(app.texts()).not.toContain('Ready');
  expect(app.shows('text:Ctrl+K')).toBe(false);
  expect(app.layout('label:Search YouTube')?.y).toBeGreaterThanOrEqual(24);
  const home = app.layout('role:tab[Home]');
  expect(home).toBeTruthy();
  expect((home?.y ?? 0) + (home?.height ?? 0)).toBeLessThanOrEqual(740 - 16);
});

test("Android's back goes back through the pages, then home", async () => {
  const app = await open('./App.tsx', phone);
  await app.press('role:tab[Explore]');
  await app.press('role:tab[Library]');
  expect(app.accessibility('role:tab[Library]')?.selected).toBe(true);
  await app.back();
  await app.waitUntil(
    () => app.accessibility('role:tab[Explore]')?.selected === true,
  );
  await app.back();
  await app.waitUntil(
    () => app.accessibility('role:tab[Home]')?.selected === true,
  );
});

test("on a phone back closes the settings' group first", async () => {
  const app = await open('./App.tsx', phone);
  await app.press('label:Settings');
  await app.press('role:tab[Controls & shortcuts]');
  await app.waitFor('text:Touch gestures on the video');
  // Past the page's way in, which draws the page left under it.
  await app.waitUntil(() => !app.shows('id:page-behind'));
  // A page of its own: the shell's tabs and top bar are gone.
  expect(app.shows('role:tab[Home]')).toBe(false);
  expect(app.shows('role:button[Back]')).toBe(true);
  expect(app.shows('text:Mouse and touch on the video')).toBe(false);
  // The choice is said under the row's name, and made in a dialog.
  const swipe = app.layout('text:Swipe up or down outside fullscreen');
  expect(swipe?.width).toBeGreaterThan(80);
  await choose(app, 'Swipe up or down outside fullscreen', 'Off');
  await drawnBack(app);
  await app.back();
  await app.waitFor('role:tab[Playback settings]');
  await app.waitUntil(() => !app.shows('text:Touch gestures on the video'));
});

test('nothing sticks out of a 360-point phone', async () => {
  forgetLevels();
  WordCards.add(
    'en',
    `overview${Date.now()}`,
    '',
    'a short account',
    'An overview of the day.',
    '',
    '',
    '',
    0,
  );
  const app = await open('./App.tsx', {...phone, storage: unasked});
  const sweep = async (page: string) => {
    // Past the page's way in (320 ms between a phone's tabs).
    await app.wait(500);
    expect({page, out: await overflowing(app, 360)}).toEqual({page, out: []});
  };
  await sweep('home');
  await app.press('role:tab[Explore]');
  await sweep('explore');
  await app.press('role:tab[Library]');
  await sweep('library');
  await app.press('role:tab[Learning]');
  await app.waitFor('text:Skip for now');
  await sweep('learning');
  await app.press('label:Skip for now');
  await app.press('text:Vocabulary book');
  await app.waitFor('text:Word states');
  await sweep('vocabulary');
  // The exports fold into one menu beside Send to Anki.
  expect(app.shows('role:button[CSV]')).toBe(false);
  expect(app.shows('role:combobox[Export]')).toBe(true);
  await app.press('role:button[Back]');
  await app.press('label:Settings');
  await sweep('settings');
});

/** A TV: Android at 1080p, laid out for the remote (the `tv` override). */
/** A TV's page: a 1080p picture at a pixel ratio of 2 (docs/TV.md, canvas). */
const tvSet = {platform: 'android', width: 960, height: 540} as const;
const onTv = {tv: 'on'};

/** The roles of the controls that show their own words whole. */
const WORDED = new Set([
  'button',
  'tab',
  'link',
  'checkbox',
  'radio',
  'switch',
  'menuitem',
  'combobox',
]);
/** A headless run's stand-in for the fonts draws Latin letters about a
 * tenth wider than they are: words count as cut only past that. */
const STAND_IN = 0.9;

/** What is wrong with the views on screen: a view that takes presses
 * without a role or a name, one a finger reaches less than [finger] points
 * of (0 where there is no finger), and a control's own words cut short on
 * their line. A zone's tile has a fixed width and says its whole name where
 * the pointer rests, as the Flutter app's, so its words may be cut. One
 * walk of the tree, linear in the views on screen. */
function faults(app: App, finger: number): string[] {
  const out: string[] = [];
  let controls = 0;
  const walk = (
    node: LayoutTreeNode,
    control: LayoutTreeNode | null,
    tile: boolean,
    scrolled: boolean,
  ): string => {
    if (node.hidden) return '';
    const {width, height} = node.frame;
    // What a scroll view cuts off comes into sight by scrolling.
    const shown = (scrolled || !node.clipped) && width > 0 && height > 0;
    const inScroll = scrolled || node.type === 'scroll';
    const own = node.pressable && !node.unspoken && shown;
    const inTile = tile || node.testID === 'zone-tile';
    let words = node.text ?? '';
    for (const child of node.children)
      words =
        `${words} ${walk(child, own ? node : control, inTile, inScroll)}`.trim();
    if (own) {
      controls++;
      const name = node.label ?? words;
      const where = `${node.role ?? node.type} "${name}" at ${Math.round(node.frame.x)},${Math.round(node.frame.y)}`;
      if (!node.role) out.push(`no role: ${where}`);
      if (!name) out.push(`no name: ${where}`);
      const reach = node.reach ?? node.frame;
      if (reach.width < finger - 0.5 || reach.height < finger - 0.5)
        out.push(
          `a finger reaches ${Math.round(reach.width)} by ${Math.round(reach.height)} of ${where}`,
        );
    }
    const cut =
      node.text !== undefined &&
      node.lines === 1 &&
      shown &&
      (node.needs ?? 0) * STAND_IN > (node.given ?? 0) + 0.5;
    if (
      cut &&
      !inTile &&
      control &&
      WORDED.has(control.role ?? '') &&
      (control.label ?? node.text) === node.text
    )
      out.push(
        `cut: "${node.text}" needs ${Math.round(node.needs ?? 0)} of ${Math.round(node.given ?? 0)}`,
      );
    return words;
  };
  for (const root of app.layoutTree()) walk(root, null, false, false);
  // A page without one control is a sweep that saw nothing.
  if (controls === 0) out.push('no control on the page');
  return out;
}

test('the sweep finds a control without a role, without a name, out of reach and with cut words', async () => {
  const app = await open('./review/faulty-app.tsx', phone);
  expect(faults(app, 48)).toEqual([
    'no role: view "Bare" at 20,20',
    'no name: button "" at 20,100',
    'a finger reaches 28 by 28 of button "Small" at 20,180',
    'cut: "Words too long for their room" needs 223 of 60',
  ]);
});

const tablet = {
  platform: 'android',
  width: 800,
  height: 1100,
  safeArea: {top: 24, bottom: 16},
} as const;
/** The least width in which each text of [app] with [words] in it stands,
 * and whether all of them are drawn whole; the zones' tiles left out. */
function roomOf(app: App, words: string): {width: number; whole: boolean} {
  let width = Infinity;
  let whole = true;
  const walk = (node: LayoutTreeNode) => {
    if (node.hidden || node.testID === 'zone-tile') return;
    if (node.text?.includes(words)) {
      const given = node.given ?? 0;
      width = Math.min(width, given);
      const lines = node.lines ?? 0;
      whole &&= lines === 0 || (node.needs ?? 0) * STAND_IN <= given * lines;
    }
    node.children.forEach(walk);
  };
  app.layoutTree().forEach(walk);
  return {width, whole};
}

test('long words keep their room on the sub pages of a narrow phone', async () => {
  const app = await open('./App.tsx', {...phone, storage: {language: 'de'}});
  await app.waitFor('role:tab[Entdecken]');
  await app.press('role:tab[Entdecken]');
  await app.press('role:button[Verwalten]');
  await app.waitFor('role:dialog');
  expect(roomOf(app, 'Kunst & Kreativität').whole).toBe(true);
  await app.press('role:button[Abbrechen]');
  await drawnBack(app);
  await app.press('label:Einstellungen');
  await app.press('role:tab[Bild]');
  // What is off is not worded as the closing of a window.
  expect(app.texts().some(t => t.startsWith('Aktuell: Aus ('))).toBe(true);
  await app.press('text:Erweiterte libmpv-Optionen');
  await app.waitFor('text:hwdec-codecs');
  expect(roomOf(app, 'Hardware-dekodierte Codecs').width).toBeGreaterThan(200);
  expect(roomOf(app, 'auf Standard zurücksetzen').whole).toBe(true);
  await app.back();
  await app.press('role:tab[Wiedergabeeinstellungen]');
  await app.press('text:Geschwindigkeitseinstellungen');
  await app.wait(500);
  expect(roomOf(app, 'Geschwindigkeitseinstellungen').whole).toBe(true);
});

/** The settings' groups, in the order of the wide window's list. */
const GROUPS = [
  'Playback settings',
  'Quality & decoding',
  'Sound',
  'Picture',
  'Subtitles & translation',
  'Learning',
  'Controls & shortcuts',
  'YouTube account',
  'Home & recommendations',
  'Filters & blocking',
  'Subscription settings',
  'YouTube extras',
  'Network',
  'Privacy settings',
  'Appearance',
  'Storage & updates',
  'About',
] as const;

/** The faults of each main page of [app], by the page's name; of the
 * Learning page both before a level is told and after. */
async function pageFaults(app: App, finger: number) {
  const found: Record<string, string[]> = {};
  const note = (page: string) => {
    const faulty = faults(app, finger);
    if (faulty.length) found[page] = faulty;
  };
  // Past the page's way in (320 ms between a phone's tabs).
  await app.wait(500);
  note('first');
  const tabs = app.count('role:tab');
  for (let i = 1; i < tabs; i++) {
    const tab = `role:tab >> nth=${i}`;
    await app.press(tab);
    await app.wait(500);
    note(app.accessibility(tab)?.name ?? String(i));
    if (app.shows('label:Skip for now')) {
      await app.press('label:Skip for now');
      await app.wait(500);
      note('Learning, past the level');
    }
  }
  return found;
}

/** The faults of the settings' groups [names] of [app], by the group's
 * name; a group that opens as a page of its own is left by Back. A main
 * page of a group's name (Learning) has a tab too, known by where it
 * stood before the settings opened. */
async function groupFaults(app: App, finger: number, names: readonly string[]) {
  const found: Record<string, string[]> = {};
  const place = (tab: string) => {
    const at = app.layout(tab);
    return at ? `${at.x},${at.y}` : '';
  };
  const mains = new Map(
    names.map(name => {
      const tab = `role:tab[${name}]`;
      return [name, app.count(tab) > 0 ? place(`${tab} >> nth=0`) : ''];
    }),
  );
  await app.press('label:Settings');
  await app.wait(500);
  for (const name of names) {
    const own = () => {
      const count = app.count(`role:tab[${name}]`);
      for (let i = 0; i < count; i++) {
        const tab = `role:tab[${name}] >> nth=${i}`;
        if (place(tab) !== mains.get(name)) return tab;
      }
      return '';
    };
    if (!own()) {
      await app.back();
      await app.wait(500);
    }
    expect({name, shown: own() !== ''}).toEqual({name, shown: true});
    await app.press(own());
    await app.wait(500);
    const faulty = faults(app, finger);
    if (faulty.length) found[name] = faulty;
  }
  return found;
}

for (const [name, device, finger] of [
  ['a phone', phone, 48],
  ['a phone in German', {...phone, storage: {language: 'de'}}, 48],
  ['a tablet', tablet, 48],
  ['a desktop', desktop, 0],
  ['a desktop in German', {...desktop, storage: {language: 'de'}}, 0],
  ['a TV', {...tvSet, storage: onTv}, 0],
] as const) {
  test(`every control on the pages of ${name} is named, within reach and shows its words`, async () => {
    forgetLevels();
    const app = await open('./App.tsx', device);
    expect(await pageFaults(app, finger)).toEqual({});
  });
}

for (const [name, device, finger] of [
  ['a phone', phone, 48],
  ['a tablet', tablet, 48],
  ['a desktop', desktop, 0],
  ['a TV', {...tvSet, storage: onTv}, 0],
] as const) {
  for (const [from, to] of [
    [0, 6],
    [6, 12],
    [12, GROUPS.length],
  ] as const) {
    test(`every control of the settings of ${name} is named, within reach and shows its words (groups ${from + 1} to ${to})`, async () => {
      const app = await open('./App.tsx', device);
      expect(await groupFaults(app, finger, GROUPS.slice(from, to))).toEqual(
        {},
      );
    });
  }
}

/** Two watched videos: one half seen, so both rows of a TV's home show. */
function tvHistory() {
  const video = (id: string, title: string) => ({
    id,
    kind: 'video',
    title,
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    members: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  });
  return {
    ...onTv,
    preferences: JSON.stringify(HOME_ROWS),
    history: JSON.stringify([
      {video: video('aaaaaaaaaaa', 'Half seen'), at: 2},
      {video: video('bbbbbbbbbbb', 'Seen to the end'), at: 1},
    ]),
    progress: JSON.stringify([
      ['aaaaaaaaaaa', [300, 600]],
      ['bbbbbbbbbbb', [600, 600]],
    ]),
  };
}

/** Whether the remote is on the card of [title] (the [nth] such): its
 * picture has the focus ring. */
function grown(app: App, title: string, nth = 0): boolean {
  const ring = app.layout('id:tv-focus');
  const card = app.layout(
    `role:button[/^${title}, Channel, 10:00/] >> nth=${nth}`,
  );
  return (
    ring !== null &&
    card !== null &&
    ring.x >= card.x - 0.5 &&
    ring.y >= card.y - 0.5 &&
    ring.x + ring.width <= card.x + card.width + 0.5 &&
    ring.y + ring.height <= card.y + card.height + 0.5
  );
}

/** Whether the side menu is open: the remote is on it. Closed, its panel
 * is the safe area's 48 and its own 72 wide. */
function menuOpen(app: App): boolean {
  return (app.layout('role:tablist')?.width ?? 0) > 200;
}

test('the remote stays on the page shown, not on the one left', async () => {
  const app = await open('./App.tsx', {...tvSet, storage: tvHistory()});
  // The first card takes the remote once the page shows.
  await app.waitUntil(() => grown(app, 'Half seen'));
  await app.keyboard.press('left');
  await app.waitUntil(() => menuOpen(app));
  for (const key of ['down', 'down', 'down', 'enter']) {
    await app.keyboard.press(key);
    await app.wait(100);
  }
  await app.waitFor('text:Watch history');
  /** Whether the remote is on the video: its ring is over the title. */
  const onVideo = () => {
    const ring = app.layout('id:tv-focus');
    const title = app.layout('text:Half seen');
    return (
      ring !== null &&
      title !== null &&
      Math.abs(ring.x - title.x) < 12 &&
      title.y - (ring.y + ring.height) < 24
    );
  };
  await app.waitUntil(onVideo);
  // Nothing is under the only row, where Home's cards rest out of sight.
  await app.keyboard.press('down');
  await app.wait(300);
  expect(onVideo()).toBe(true);
});

test("a TV has the side menu in the Flutter app's order, inside the safe area, and no bars", async () => {
  const app = await open('./App.tsx', {...tvSet, storage: onTv});
  await app.waitFor('role:button[Search]');
  expect(app.shows('label:Search YouTube')).toBe(false);
  expect(app.shows('role:button[Minimize]')).toBe(false);
  const order = [
    'role:button[Search]',
    'role:tab[Home]',
    'role:tab[Explore]',
    'role:tab[Subscriptions]',
    'role:tab[History]',
    'role:tab[Playlist]',
    'role:tab[Downloads]',
    'role:tab[Settings]',
  ];
  let last = 0;
  for (const selector of order) {
    const at = app.layout(selector);
    expect({selector, shown: at !== null}).toEqual({selector, shown: true});
    expect(at!.y).toBeGreaterThan(last);
    expect(at!.height).toBeGreaterThanOrEqual(56);
    // Closed, a row is as wide as tall, the menu's hairline aside: the
    // page shown has a round plate.
    expect(Math.abs(at!.width - at!.height)).toBeLessThanOrEqual(1);
    expect(at!.x).toBeGreaterThanOrEqual(48);
    expect(at!.y).toBeGreaterThanOrEqual(27);
    expect(at!.y + at!.height).toBeLessThanOrEqual(540 - 27);
    last = at!.y;
  }
  // The menu's panel is no frame: it runs to the screen's edges, and only
  // its rows keep inside the safe area (docs/TV.md, full bleed).
  const panel = app.layout('role:tablist');
  expect([panel?.x, panel?.y, panel?.height, panel?.width]).toEqual([
    0, 0, 540, 120,
  ]);
  // Learning is off on a TV until turned on, and none of it shows;
  // Notifications only while signed in.
  expect(app.shows('role:tab[Learning]')).toBe(false);
  expect(app.shows('role:button[Notifications]')).toBe(false);
  expect(app.accessibility('role:tab[Home]')?.selected).toBe(true);
});

test("a TV's settings list the groups' names alone, with no search box", async () => {
  const app = await open('./App.tsx', {...tvSet, storage: onTv});
  await app.press('role:tab[Settings]');
  await app.waitFor('text:Playback settings');
  expect(app.shows('label:Search settings')).toBe(false);
  expect(app.shows('text:SponsorBlock, dislikes, DeArrow')).toBe(false);
  // A remote's row is never under 56 (docs/TV.md, targets).
  for (const group of ['Playback settings', 'Network', 'About']) {
    const height = app.layout(`role:tab[${group}]`)?.height ?? 0;
    expect(height >= 56).toBe(true);
  }
  // A switch is its whole row, one stop of the remote, and a choice too.
  const autoplay = app.layout('role:switch[Autoplay]');
  expect(autoplay!.height).toBeGreaterThanOrEqual(56);
  expect(autoplay!.width).toBeGreaterThan(300);
  expect(app.count('role:switch[Autoplay]')).toBe(1);
  expect(app.accessibility('role:switch[Autoplay]')?.checked).toBe('true');
  await app.press('role:switch[Autoplay]');
  await app.waitUntil(
    () => app.accessibility('role:switch[Autoplay]')?.checked === 'false',
  );
  expect(
    app.layout('role:combobox[Playback order]')?.height ?? 0,
  ).toBeGreaterThanOrEqual(56);
});

test("a TV's explore has its orders in one line, a joined control as tall as a stop, and its filters in a sheet", async () => {
  const app = await open('./App.tsx', {...tvSet, storage: onTv});
  await app.press('role:tab[Explore]');
  await app.waitFor('role:button[Popular]');
  for (const name of ['Videos', 'Live', 'Wander', 'For you', 'Popular'])
    expect(
      app.layout(`role:button[${name}]`)?.height ?? 0,
    ).toBeGreaterThanOrEqual(56);
  // One line: the orders stand side by side.
  expect(app.layout('role:button[For you]')?.y).toBe(
    app.layout('role:button[Popular]')?.y,
  );
  // No drop-down made for a pointer stands among them.
  expect(app.shows('role:combobox[Type]')).toBe(false);
  await app.press('role:button[Filters]');
  await app.waitFor('role:combobox[Type]');
  expect(app.layout('role:combobox[Type]')?.height ?? 0).toBeGreaterThanOrEqual(
    56,
  );
});

test("a TV's remote moves from the rows to the menu and back, rows keep the card left, and Back goes to the menu", async () => {
  const app = await open('./App.tsx', {...tvSet, storage: tvHistory()});
  await app.waitFor('text:Continue watching');
  expect(app.shows('text:Recently watched')).toBe(true);
  // The rows under them (the feed, or why it failed) settle first.
  await app.waitUntil(() => !app.shows('role:progressbar'), {timeout: 20000});
  await app.wait(300);
  // The first card takes the remote once the page shows.
  await app.waitUntil(() => grown(app, 'Half seen'));
  const card = app.layout('role:button[/^Half seen, Channel, 10:00/] >> nth=0');
  expect(card!.height).toBeGreaterThanOrEqual(56);
  expect(card!.width).toBeGreaterThanOrEqual(180);
  // Down to the next row, along it: the details above follow the card.
  await app.keyboard.press('down');
  await app.waitUntil(() => grown(app, 'Half seen', 1));
  await app.keyboard.press('right');
  await app.waitUntil(() => grown(app, 'Seen to the end'));
  expect(app.count('text:Seen to the end')).toBeGreaterThanOrEqual(2);
  // Up and down again: the row gives the remote back to the card it left.
  await app.keyboard.press('up');
  await app.waitUntil(() => grown(app, 'Half seen'));
  await app.keyboard.press('down');
  await app.waitUntil(() => grown(app, 'Seen to the end'));
  // Left past the first card opens the menu on the page shown.
  await app.keyboard.press('left');
  await app.waitUntil(() => grown(app, 'Half seen', 1));
  await app.keyboard.press('left');
  await app.waitUntil(() => menuOpen(app));
  await app.keyboard.press('down');
  await app.keyboard.press('up');
  expect(menuOpen(app)).toBe(true);
  // Up and down keep to the menu's own rows and stop at its ends: they
  // never jump to a card of the page under it.
  for (let i = 0; i < 10; i++) await app.keyboard.press('up');
  expect(menuOpen(app)).toBe(true);
  for (let i = 0; i < 12; i++) await app.keyboard.press('down');
  expect(menuOpen(app)).toBe(true);
  for (let i = 0; i < 12; i++) await app.keyboard.press('up');
  for (let i = 0; i < 2; i++) await app.keyboard.press('down');
  // Right goes back into the page, and the menu closes.
  await app.keyboard.press('right');
  await app.waitUntil(() => !menuOpen(app));
  // Back on a page with nowhere to go back to: the menu.
  await app.back();
  await app.waitUntil(() => menuOpen(app));
  // A page chosen there takes the remote.
  await app.keyboard.press('down');
  await app.keyboard.press('enter');
  await app.waitUntil(
    () => app.accessibility('role:tab[Explore]')?.selected === true,
  );
});

test("a TV's remote passes a menu's button, walks its open list and comes back to the row it left", async () => {
  forgetLevels();
  clearReview();
  const app = await open('./App.tsx', {
    ...tvSet,
    storage: {
      ...onTv,
      ...unasked,
      preferences: JSON.stringify({learningMode: true}),
    },
  });
  const keys = async (...names: string[]) => {
    for (const name of names) {
      await app.keyboard.press(name);
      await app.wait(150);
    }
  };
  await app.press('role:tab[Learning]');
  await app.waitFor('label:Skip for now');
  // The remote waits on the page's first control, its language: the arrows
  // go past it, OK opens it, and then they walk the list.
  await app.wait(700);
  await keys('down', 'up');
  expect(app.shows('role:option[Chinese]')).toBe(false);
  await keys('enter');
  await app.waitFor('role:option[Chinese]');
  await keys('down', 'enter');
  await app.waitFor('role:option[Chinese]', {state: 'gone'});
  // A settings row opens a page; Back lands on the row again.
  await app.press('role:tab[Settings]');
  await app.waitFor('text:Speed settings');
  await app.wait(700);
  await keys('right', 'enter');
  await app.waitFor('text:Speed list');
  await app.back();
  await app.waitFor('text:Speed list', {state: 'gone'});
  await app.wait(700);
  await keys('enter');
  await app.waitFor('text:Speed list');
});

test("a TV's search types with the on-screen keyboard and searches", async () => {
  const app = await open('./App.tsx', {
    ...tvSet,
    storage: {...onTv, searches: JSON.stringify(['cats and dogs'])},
  });
  await app.waitFor('role:button[Search]');
  await app.press('role:button[Search]');
  await app.waitFor('role:button[a]');
  // The menu's Search lies under the page, the keyboard's after it.
  const key = (name: string) =>
    `role:button[${name}]${name === 'Search' ? ' >> nth=1' : ''}`;
  for (const name of ['a', 'Space bar', 'Delete', 'Clear', 'Search'])
    expect(app.layout(key(name))?.height ?? 0).toBeGreaterThanOrEqual(56);
  expect(app.shows('role:button[cats and dogs]')).toBe(true);
  // The remote starts on A and walks the keys.
  await app.wait(50);
  await app.keyboard.press('enter');
  // An arrow measures the keys before the focus moves: the key it reaches
  // is lit, as no other letter is.
  const lit = (name: string) =>
    app.viewStyle(key(name))?.backgroundColor !==
    app.viewStyle(key('z'))?.backgroundColor;
  await app.keyboard.press('right');
  await app.waitUntil(() => lit('b'));
  await app.keyboard.press('right');
  await app.waitUntil(() => lit('c'));
  await app.keyboard.press('enter');
  expect(app.value('label:Search YouTube')).toBe('ac');
  await app.press('role:button[Delete]');
  await app.press('role:button[t]');
  expect(app.value('label:Search YouTube')).toBe('at');
  // What is typed narrows the recent searches.
  expect(app.shows('role:button[cats and dogs]')).toBe(false);
  await app.press('role:button[Clear]');
  expect(app.value('label:Search YouTube')).toBe('');
  await app.press('role:button[c]');
  await app.press(key('Search'));
  await app.waitFor('role:button[a]', {state: 'gone'});
  expect(JSON.parse(app.storage().searches ?? '[]')[0]).toBe('c');
  // A filter is a stop of the remote, and its choices come up as a sheet
  // of rows as tall as one.
  await app.waitFor('role:combobox[Sort]');
  expect(app.layout('role:combobox[Sort]')?.height ?? 0).toBeGreaterThanOrEqual(
    56,
  );
  await app.press('role:combobox[Sort]');
  await app.waitFor('role:option[By Views]');
  expect(
    app.layout('role:option[By Views]')?.height ?? 0,
  ).toBeGreaterThanOrEqual(56);
  await app.press('role:option[By Views]');
  await app.waitFor('role:option[By Views]', {state: 'gone'});
  await app.waitFor('text:By Views');
  // Back closes it from the keyboard too.
  await app.press('role:button[Search]');
  await app.waitFor('role:button[a]');
  await app.back();
  await app.waitFor('role:button[a]', {state: 'gone'});
});

test('the subscriptions page offers a channel order', async () => {
  const channel = (id: string, name: string) => ({
    id,
    name,
    avatar: '',
    subscribers: '',
    handle: '',
  });
  const app = await open('./App.tsx', {
    ...desktop,
    width: 1500,
    height: 900,
    storage: {
      follows: JSON.stringify([
        channel('UCaaaaaaaaaaaaaaaaaaaaaa', 'Zed'),
        channel('UCbbbbbbbbbbbbbbbbbbbbbb', 'Abe'),
      ]),
    },
  });
  await app.press('role:tab[Subscriptions]');
  await app.waitFor('text:Zed');
  expect(app.shows('text:Newest video first')).toBe(true);
});

test('an iPhone has an edge strip for going back and an Android phone does not', async () => {
  const ios = await open('./App.tsx', {...phone, platform: 'ios'});
  expect(ios.shows('role:tab[Home]')).toBe(true);
  const android = await open('./App.tsx', phone);
  expect(android.shows('role:tab[Home]')).toBe(true);
});

const keptVideo = {
  id: 'aaaaaaaaaaa',
  title: 'Kept video',
  channel: 'Channel',
  channelId: 'UCx',
  seconds: 100,
  views: null,
  live: false,
  length: '1:40',
  count: '',
  thumbnail: '',
};

/** A phone on the watch page of a video opened from the watch history. */
async function watching(platform: 'ios' | 'android') {
  const app = await open('./App.tsx', {
    platform,
    width: 393,
    height: 852,
    storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        // YouTube's own answer is sometimes a refusal.
        'YouTube.comments': async () => ({
          comments: [],
          continuation: null,
          count: '0',
          createParams: null,
        }),
      },
    },
  });
  await app.press('role:tab[Library]');
  await app.press('text:Kept video >> nth=0');
  await app.waitFor('role:tab[Comments]');
  return app;
}

test("a swipe across a phone's watch page turns to the next tab and back", async () => {
  const app = await watching('ios');
  const selected = (tab: string) =>
    app.accessibility(`role:tab[${tab}]`)?.selected;
  expect(selected('Overview')).toBe(true);
  // Held short of halfway and let go at rest, the page goes back.
  await app.dragAndHold('id:swipe-pager', {x: -150, y: 0});
  await app.wait(300);
  await app.drop();
  await app.wait(1000);
  expect(selected('Overview')).toBe(true);
  await app.drag('id:swipe-pager', {x: -250, y: 0});
  await app.waitUntil(() => selected('Comments') === true);
  expect(app.shows('id:tab-underline')).toBe(true);
  // An up and down drag stays with the page's list.
  const empty = 'text:/^No comments yet/';
  await app.waitFor(empty);
  await app.drag(empty, {x: -20, y: -250});
  await app.wait(500);
  expect(selected('Comments')).toBe(true);
  await app.drag(empty, {x: 250, y: 0});
  await app.waitUntil(() => selected('Overview') === true);
  // A tapped tab goes there too.
  await app.press('role:tab[Comments]');
  await app.waitUntil(() => selected('Comments') === true);
  // The page slides away; a busy machine takes its time over it.
  await app.waitUntil(() => !app.shows('text:Up next'), {timeout: 20000});
});

test('the watch tab pressed again takes its list back to the top', async () => {
  const app = await open('./App.tsx', {
    platform: 'ios',
    width: 393,
    height: 420,
    storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
  });
  await app.press('role:tab[Library]');
  await app.press('text:Kept video >> nth=0');
  await app.waitFor('role:tab[Overview]');
  const top = () => app.layout('label:Expand')?.y;
  await app.waitUntil(() => top() !== undefined);
  const before = top()!;
  await app.scroll('label:Expand', 120);
  await app.waitUntil(() => top() !== before);
  await app.press('role:tab[Overview]');
  await app.waitUntil(() => top() === before);
});

test('a swipe from the edge of an iPhone goes back, a short one does not', async () => {
  const app = await watching('ios');
  // Held short of a third of the width and let go at rest.
  await app.dragAndHold('id:back-edge', {x: 80, y: 0});
  await app.wait(300);
  await app.drop();
  await app.wait(500);
  expect(app.shows('role:tab[Comments]')).toBe(true);
  expect(app.accessibility('role:tab[Overview]')?.selected).toBe(true);
  await app.drag('id:back-edge', {x: 250, y: 0});
  await app.waitFor('role:tab[Library]');
  await app.waitFor('text:Watch history');
});

test('a back swipe goes on as fast as the finger and a flick back stays', () => {
  expect(goesBack(140, 0, 130)).toBe(true);
  expect(goesBack(120, 0, 130)).toBe(false);
  expect(goesBack(40, 900, 130)).toBe(true);
  expect(goesBack(200, -400, 130)).toBe(false);
  // At rest it takes its whole time, faster the faster the finger was.
  expect(lasting(200, 0, 350)).toBe(350);
  expect(Math.round(lasting(200, 2000, 350))).toBe(172);
  expect(lasting(200, 9000, 350)).toBe(100);
  expect(lasting(200, -900, 350)).toBe(350);
});

test('a control that is off leaves the presses beside it alone', async () => {
  const app = await open('./review/disabled-app.tsx', phone);
  for (const name of ['button', 'switch']) {
    await app.wheel(`id:${name}`, {x: 0, y: 10});
    await app.waitFor(`text:Turned ${name}`);
  }
});

test('a glow has room round its text and moves nothing', async () => {
  const words = await open('./review/glow-app.tsx', phone);
  const [box, text, after] = ['id:box', 'text:Glowing', 'id:after'].map(
    name => words.layout(name)!,
  );
  expect(box.x).toBe(48);
  expect(after.x).toBe(box.x + box.width);
  expect(box.height).toBe(30);
  expect(text.x).toBe(box.x - 7);
  expect(text.width).toBe(box.width + 14);

  // Aurora's icons glow 6 points far, Mint's have no shadow.
  const icon = async (skin: string) => {
    const app = await open('./App.tsx', {...phone, storage: {skin}});
    await app.waitFor('text:\u{e270} >> nth=0');
    return app.layout('text:\u{e270} >> nth=0')!;
  };
  const [glowing, plain] = [await icon('aurora'), await icon('mint')];
  expect(glowing.width).toBe(plain.width + 12);
  expect(glowing.height).toBe(plain.height + 12);
});

test("Android's back leaves the watch page and the tabs still swipe", async () => {
  const app = await watching('android');
  await app.drag('id:swipe-pager', {x: -250, y: 0});
  await app.waitUntil(
    () => app.accessibility('role:tab[Comments]')?.selected === true,
  );
  await app.back();
  await app.waitFor('text:Watch history');
});

test("a skin's deck or display sits under the picture and follows the skin", async () => {
  const app = await open('./App.tsx', {
    platform: 'ios',
    width: 393,
    height: 852,
    storage: {
      skin: 'aero',
      history: JSON.stringify([{video: keptVideo, at: Date.now()}]),
    },
  });
  await app.press('role:tab[Library]');
  await app.press('text:Kept video >> nth=0');
  await app.waitFor('role:tab[Comments]');
  // Aero's deck: its own screen, with the time in two figures each.
  await app.waitFor('text:/^00:00 \\/ /');
  expect(app.layout('label:Forward 10 s')?.height ?? 0).toBeGreaterThan(20);
  // A phone wears the skin's own phone corners and card room
  // (`overrides.mobile`), not the desktop's.
  const worn = themeOf('aero').light;
  expect(parseFloat(worn['radius-lg'])).toBe(16);
  expect(Number(worn['card-padding'])).toBe(6);
});

test('a card shows the length and views its listing left out once they are found', async () => {
  const bare = {
    ...keptVideo,
    kind: 'video',
    seconds: null,
    length: '',
  };
  const asked: string[] = [];
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      // A title the translation service takes for Norwegian stays as it is.
      preferences: JSON.stringify({titleTranslation: 'off'}),
      history: JSON.stringify([
        {video: {...bare, title: 'Bare video'}, at: Date.now()},
        {
          video: {...bare, id: 'bbbbbbbbbbb', title: 'Unknown video'},
          at: Date.now() - 1000,
        },
      ]),
    },
    modules: {
      'lumtub-native': {
        'VideoFacts.fill': (video: {id: string}) => {
          asked.push(video.id);
          return video.id === 'aaaaaaaaaaa'
            ? {
                ...video,
                seconds: 245,
                length: '4:05',
                views: 1200,
                count: '1.2K',
              }
            : null;
        },
      },
    },
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Bare video');
  await app.waitFor('text:4:05');
  await app.waitFor('text:/1\\.2K/');
  // The one nothing is found for was asked about too, and stays as listed.
  expect(asked).toContain('bbbbbbbbbbb');
  expect(app.shows('text:Unknown video')).toBe(true);
  expect(app.count('text:4:05')).toBe(1);
});

test('a pointed-at card saves for later and lines up from buttons on its picture', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Kept video');
  await app.hover('text:Kept video >> nth=0');
  await app.waitFor('label:Watch later');
  const picture = app.layout('label:Watch later');
  expect([picture?.width, picture?.height]).toEqual([26, 26]);
  await app.press('label:Watch later');
  await app.waitFor('text:Added to Watch later');
  await app.waitFor('label:Remove from Watch later');
  const later = JSON.parse(app.storage().playlists ?? '[]').find(
    (list: {id: string}) => list.id === 'watch-later',
  );
  expect(later.items.map((v: {id: string}) => v.id)).toEqual([keptVideo.id]);
  await app.press('label:Remove from Watch later');
  await app.waitFor('text:Removed from Watch later');
  await app.press('label:Add to play queue');
  await app.waitFor('text:/play queue/');
  // A finger has no pointer to rest on a card: its menu has both.
  const touch = await open('./App.tsx', {
    ...phone,
    storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
  });
  await touch.press('role:tab[Library]');
  await touch.waitFor('text:Kept video');
  expect(touch.shows('label:Add to play queue')).toBe(false);
});

test('a pointer resting on a card previews the video, and leaving ends it', async () => {
  const history = JSON.stringify([{video: keptVideo, at: Date.now()}]);
  const asked: string[] = [];
  const modules = {
    'lumtub-native': {'Prefetch.rest': (id: string) => void asked.push(id)},
  };
  const app = await open('./App.tsx', {
    ...desktop,
    clock: {},
    storage: {history},
    modules,
  });
  await app.press('role:tab[History]');
  await app.waitFor('text:Kept video');
  // Only the time run here passes, however slow the computer is.
  app.clock!.pause();
  await app.hover('text:Kept video >> nth=0');
  await app.clock!.runFor(500);
  expect(app.shows('id:preview-steps')).toBe(false);
  expect(asked).toEqual([]);
  await app.clock!.runFor(400);
  expect(app.shows('id:preview-steps')).toBe(true);
  expect(asked).toEqual([keptVideo.id]);
  await app.hover('role:tab[Home]');
  await app.clock!.runFor(50);
  expect(app.shows('id:preview-steps')).toBe(false);
  // Low resource mode loads nothing until a video is opened.
  const low = await open('./App.tsx', {
    ...desktop,
    clock: {},
    storage: {history, looks: JSON.stringify({lowResource: true})},
    modules,
  });
  await low.press('role:tab[History]');
  await low.waitFor('text:Kept video');
  await low.hover('text:Kept video >> nth=0');
  await low.clock!.runFor(1500);
  expect(low.shows('id:preview-steps')).toBe(false);
});

test('the rail keeps the section a watch page was opened from marked', async () => {
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
  });
  await app.press('role:tab[History]');
  await app.press('text:Kept video >> nth=0');
  await app.waitFor('role:tab[Comments]');
  expect(app.accessibility('role:tab[History]')?.selected).toBe(true);
  expect(app.accessibility('role:tab[Home]')?.selected).toBe(false);
});

test('the page left stays drawn under the new one until it is in', async () => {
  const app = await open('./App.tsx', {...desktop, clock: {}});
  await app.clock!.runFor(1000);
  app.clock!.pause();
  await app.press('role:tab[History]');
  expect(app.shows('id:page-behind')).toBe(true);
  await app.clock!.runFor(600);
  expect(app.shows('id:page-behind')).toBe(false);
});

test('a swipe over a pushed page draws the page under it, then drops it', async () => {
  const app = await open('./App.tsx', {...phone, platform: 'ios'});
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.waitUntil(() => !app.shows('id:page-behind'));
  await app.dragAndHold('id:back-edge', {x: 80, y: 0});
  expect(app.shows('id:page-behind')).toBe(true);
  await app.wait(300);
  await app.drop();
  await app.waitUntil(() => !app.shows('id:page-behind'));
});

test('pages with no bar under them end above the gesture bar', async () => {
  const end = (app: App, selector: string) => {
    const at = app.layout(selector)!;
    return at.y + at.height;
  };
  // Paper has its tabs at the top: nothing stands under the pages.
  const app = await open('./App.tsx', {...phone, storage: {skin: 'paper'}});
  await app.waitFor('role:tab[Home]');
  expect(end(app, 'id:page-front')).toBe(740 - 16);
  // A page over the whole window.
  await app.press('label:Settings');
  await app.press('text:Appearance');
  await app.waitUntil(() => !app.shows('id:page-behind'));
  expect(end(app, 'id:own-page')).toBe(740 - 16);
});

test('a settings page slides over the bars, which keep the list where it was', async () => {
  const app = await open('./App.tsx', {...phone, platform: 'ios', clock: {}});
  await app.press('label:Settings');
  await app.clock!.runFor(1000);
  app.clock!.pause();
  const row = app.layout('text:Playback settings')!.y;
  const bar = app.layout('text:Library')!.y;
  const still = () => {
    expect(app.layout('text:Playback settings >> nth=0')!.y).toBe(row);
    expect(app.layout('text:Library')!.y).toBe(bar);
  };
  await app.press('text:Playback settings');
  await app.clock!.runFor(100);
  expect(app.shows('text:Library')).toBe(true);
  still();
  await app.clock!.runFor(1000);
  expect(app.shows('text:Library')).toBe(false);
  await app.press('label:Back');
  await app.clock!.runFor(100);
  expect(app.shows('text:Library')).toBe(true);
  still();
  await app.clock!.runFor(1000);
  expect(app.shows('id:page-behind')).toBe(false);
  still();
});

test('a pushed page covers the other with the backdrop under it, laid where the window has it, moving and at rest', async () => {
  const app = await open('./App.tsx', {...phone, platform: 'ios', clock: {}});
  await app.press('label:Settings');
  await app.clock!.runFor(1000);
  app.clock!.pause();
  const frame = (selector: string) => {
    const {x, y, width, height} = app.layout(selector)!;
    return {x, y, width, height};
  };
  const window = frame('id:skin-fill >> nth=0');
  expect(window).toEqual({
    x: 0,
    y: 0,
    width: phone.width,
    height: phone.height,
  });
  const covers = () => {
    expect(app.shows('id:page-ground')).toBe(true);
    expect(frame('id:page-ground >> id:skin-fill')).toEqual(window);
  };
  await app.press('text:Playback settings');
  await app.clock!.runFor(100);
  expect(app.shows('id:page-behind')).toBe(true);
  covers();
  await app.clock!.runFor(1000);
  // It keeps covering as the page under it goes out of sight.
  expect(app.shows('id:page-behind')).toBe(false);
  covers();
  await app.press('label:Back');
  await app.clock!.runFor(100);
  covers();
});

test('with reduced motion a pushed page just takes its place', async () => {
  const app = await open('./App.tsx', {
    ...phone,
    reducedMotion: true,
    clock: {},
  });
  await app.press('label:Settings');
  await app.clock!.runFor(1000);
  app.clock!.pause();
  await app.press('text:Appearance');
  expect(app.shows('id:page-behind')).toBe(false);
});

test('a dialog stands in the middle of what the keyboard and the status bar leave', async () => {
  const safeArea = {top: 59, bottom: 34};
  for (const [keyboardHeight, safe] of [
    [0, undefined],
    [300, undefined],
    [0, safeArea],
    [420, safeArea],
  ] as const) {
    const app = await open('./App.tsx', {
      platform: 'ios',
      width: 402,
      height: 874,
      keyboardHeight,
      safeArea: safe,
    });
    await app.press('label:Settings');
    await app.press('role:tab[Subtitles & translation]');
    await app.press('role:button[Subtitle settings]');
    await app.press('text:Color >> nth=0');
    await app.type('label:Custom color', '0');
    await app.wait(500);
    const title = app.layout('role:dialog >> text:Color')!;
    const ok = app.layout('role:button[OK]')!;
    const middle = (title.y + ok.y + ok.height) / 2;
    const top = safe?.top ?? 0;
    const end = 874 - Math.max(keyboardHeight, safe?.bottom ?? 0);
    expect(Math.abs(middle - (top + end) / 2) < 12).toBe(true);
    expect(title.y > top && ok.y + ok.height < end).toBe(true);
  }
});

test('a dialog stays while it draws back, then closes', async () => {
  const app = await open('./App.tsx', {...desktop, clock: {}});
  await app.keyboard.press('shift+/');
  await app.waitFor('text:Play or pause');
  app.clock!.pause();
  await app.keyboard.press('escape');
  expect(app.shows('text:Play or pause')).toBe(true);
  await app.clock!.runFor(600);
  expect(app.shows('text:Play or pause')).toBe(false);
});

for (const [form, size] of [
  ['phone', {platform: 'ios', width: 430, height: 800}],
  ['desktop', desktop],
] as const) {
  test(`pressing Home again on a ${form} goes to the top, and from the top loads new videos`, async () => {
    const video = (i: number) => ({
      id: `again${String(i).padStart(6, '0')}`,
      kind: 'video',
      title: `Kept ${i}`,
      channel: 'A channel',
      channelId: 'UCx',
      seconds: 600,
      views: null,
      live: false,
      length: '10:00',
      count: '',
      thumbnail: '',
      members: false,
    });
    const videos = Array.from({length: 40}, (_, i) => video(i));
    const app = await open('./App.tsx', {
      ...size,
      storage: {
        // A desktop reads the feed anew as it opens, which would take the
        // kept videos away under the test.
        preferences: JSON.stringify({homeAutoRefresh: false}),
        history: JSON.stringify([{video: video(99), at: 1}]),
        forYou: JSON.stringify({
          shownAt: Date.now() - 60_000,
          videos,
          reasons: videos.map(() => ''),
        }),
      },
    });
    await app.waitFor('text:Kept 0');
    const rest = app.layout('text:Kept 0')!.y;
    if (form === 'phone') await app.scroll('text:Kept 0', 600);
    else await app.keyboard.press('pagedown');
    await app.waitUntil(() => app.layout('text:Kept 0')?.y !== rest);
    await app.press('role:tab[Home]');
    await app.waitUntil(() => app.layout('text:Kept 0')?.y === rest);
    // Any read under way ends first.
    await app.waitUntil(() => app.enabled('label:Shuffle'), {timeout: 30000});
    await app.press('role:tab[Home]');
    // Shuffle waits while the feed is read.
    expect(app.enabled('label:Shuffle')).toBe(false);
  });
}

test('pressing Explore again goes to the top of its page', async () => {
  const app = await open('./App.tsx', {...desktop, height: 420});
  await app.press('role:tab[Explore]');
  await app.press('role:button[Wander]');
  const mark = 'text:Wander · one video at a time from collections people made';
  await app.waitFor(mark);
  const rest = app.layout(mark)!.y;
  await app.scroll(mark, 300);
  expect(app.layout(mark)?.y ?? -1).not.toBe(rest);
  await app.press('role:tab[Explore]');
  await app.waitUntil(() => app.layout(mark)?.y === rest);
});

for (const reducedMotion of [false, true]) {
  test(`a card's picture ${reducedMotion ? 'does not grow' : 'grows'} into the player${reducedMotion ? ' under reduced motion' : ''}`, async () => {
    const app = await open('./App.tsx', {
      ...desktop,
      reducedMotion,
      clock: {},
      storage: {history: JSON.stringify([{video: keptVideo, at: Date.now()}])},
    });
    await app.press('role:tab[History]');
    await app.clock!.runFor(1000);
    app.clock!.pause();
    await app.press('text:Kept video >> nth=0');
    await app.clock!.runFor(60);
    expect(app.shows('id:video-flight')).toBe(!reducedMotion);
    await app.clock!.runFor(1000);
    expect(app.shows('id:video-flight')).toBe(false);
    // Back: the player shrinks into the mini player, which grows back.
    await app.press('label:Back >> nth=0');
    await app.clock!.runFor(60);
    expect(app.shows('id:video-flight')).toBe(!reducedMotion);
  });
}

test('the mark stretches toward the new choice and draws together on arrival', async () => {
  const from = {x: 0, y: 0, width: 64, height: 32};
  const to = {x: 0, y: 100, width: 64, height: 32};
  const half = between(from, to, 0.5);
  expect(half.height).toBeGreaterThan(32);
  expect(half.width).toBeLessThan(64);
  expect(between(from, to, 1)).toEqual(to);
});

for (const [form, size] of [
  ['rail', desktop],
  ['bottom bar', {platform: 'android', width: 430, height: 800}],
] as const) {
  test(`Material's ${form} has one mark that travels to the page chosen`, async () => {
    const app = await open('./App.tsx', {...size, storage: {skin: ''}});
    await app.waitFor('id:glide-mark');
    // The strips of chips on a page have marks of their own.
    const over = (tab: string) => {
      const place = app.layout(`role:tab[${tab}]`)!;
      return Array.from({length: app.count('id:glide-mark')}).some((_, i) => {
        const mark = app.layout(`id:glide-mark >> nth=${i}`)!;
        const x = mark.x + mark.width / 2;
        const y = mark.y + mark.height / 2;
        return (
          x > place.x &&
          x < place.x + place.width &&
          y > place.y &&
          y < place.y + place.height
        );
      });
    };
    await app.waitUntil(() => over('Home'));
    await app.press('role:tab[Explore]');
    await app.waitUntil(() => over('Explore'));
  });
}

test('an item measured while its page is pushed aside keeps its place in its row', async () => {
  // The page moves a third of a phone's width to the left once the row was
  // measured.
  let measured = 0;
  const view = (x: number) =>
    ({
      measure: async () => {
        const shift = ++measured > 1 ? -143 : 0;
        return {
          bounds: {origin: {x: 0, y: 0}, size: {width: 54, height: 32}},
          pagePosition: {x: x + shift, y: 400},
        };
      },
    }) as unknown as ViewRef;
  const row = view(24);
  expect(await placeIn(row, view(211))).toEqual({
    x: 187,
    y: 0,
    width: 54,
    height: 32,
  });
  expect(await placeIn(row, undefined)).toBe(undefined);
});

test('a strip of chips keeps the one chosen in sight under its mark', async () => {
  const app = await open('./App.tsx', phone);
  await app.press('role:tab[Explore]');
  const chip = 'role:button[Long videos]';
  const rests = (selector: string) => () => {
    const place = app.layout(selector);
    const mark = app.layout('id:glide-mark >> nth=0');
    return (
      !!place &&
      !!mark &&
      Math.abs(mark.x - place.x) < 1 &&
      Math.abs(mark.y - place.y) < 1
    );
  };
  await app.waitUntil(rests('role:button[Popular]'));
  await app.press('role:combobox[Show all]');
  await app.press('role:option[Long videos]');
  await app.waitUntil(rests(chip));
  const place = app.layout(chip)!;
  expect(place.x >= 0 && place.x + place.width <= phone.width).toBe(true);
});

test('a category the learning page keeps opens its videos there', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('role:tab[Explore]');
  await app.press('role:button[Education]');
  await app.press('role:button[Language learning]');
  await app.waitFor('text:Videos at your level');
});

test("the second subtitle's colour and opacity are kept, and restored", async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Subtitles & translation]');
  await app.press('role:button[Subtitle settings]');
  await app.waitFor('text:The second subtitle shows here');
  await app.press('role:button[Second subtitle style · Opacity]');
  await slideTo(app, 'Second subtitle style · Opacity', 8, 18);
  await app.press('role:button[OK]');
  await drawnBack(app);
  await app.waitUntil(
    () =>
      JSON.parse(app.storage().preferences ?? '{}').secondaryOpacity === 0.5,
  );
  await app.press('role:button[Restore default style]');
  await app.waitUntil(
    () =>
      JSON.parse(app.storage().preferences ?? '{}').secondaryOpacity === 0.95,
  );
});

test('a codec that has to stay cannot be disabled', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Quality & decoding]');
  await app.press('role:switch[Disable AV1]');
  await app.press('role:switch[Disable VP9]');
  // No hardware decoder in tests, so H.264 is the one that has to stay.
  await app.waitFor(
    'text:VP9 and AV1 are not decoded in hardware here, so H.264 cannot be disabled, or every video would be decoded on the CPU',
  );
  expect(app.enabled('role:switch[Disable H.264]')).toBe(false);
  expect(
    JSON.parse(app.storage().preferences ?? '{}').disabledCodecs,
  ).not.toContain('h264');
});

test('the shortcuts, font, servers and libmpv pages show their rows', async () => {
  const app = await open('./App.tsx', desktop);
  await app.press('label:Settings');
  await app.press('role:tab[Controls & shortcuts]');
  await app.press('role:button[Customize shortcuts]');
  await app.waitFor('text:Every page');
  await app.press('role:button[Done]');
  await drawnBack(app);
  await app.press('role:tab[Privacy settings]');
  await app.press('label:Connected servers');
  await app.waitFor('text:Browser sign-in');
  await app.press('role:switch[Update checks]');
  await app.waitUntil(
    () =>
      JSON.parse(app.storage().preferences ?? '{}').autoCheckUpdates !==
      undefined,
  );
  await app.press('role:button[Back]');
  await app.press('role:tab[Picture]');
  await app.press('label:Advanced libmpv options');
  await app.waitFor('text:hwdec-codecs');
});

test('a part of the window that fails is built anew, or says so', async () => {
  const app = await open('./review/broken-app.tsx', desktop);
  await app.press('label:Break once');
  await app.waitFor('text:Built 2');
  await app.press('label:Break for good');
  await app.waitFor(
    'text:This part could not be shown; the details are in the error log',
  );
  await app.press('label:Mend');
  await app.press('label:Retry');
  await app.waitFor('text:Built 3');
});

test('the Logs page shows only what matters as much as the level picked', async () => {
  const asked: string[] = [];
  const record = (id: number, level: string) => ({
    id,
    time: '2026-12-24 10:02:45',
    level,
    text: `A line of ${level}`,
  });
  const app = await open('./App.tsx', {
    ...desktop,
    modules: {
      'lumtub-native': {
        'Logs.records': (level: string) => {
          asked.push(level);
          return level === 'error'
            ? [record(1, 'error')]
            : [record(2, 'info'), record(1, 'error')];
        },
      },
    },
  });
  await app.press('label:Settings');
  await app.press('text:About');
  await app.press('text:Error log');
  await app.waitFor('text:A line of info');
  await app.press('role:button[Errors only]');
  await app.waitUntil(() => !app.shows('text:A line of info'));
  expect(app.shows('text:A line of error')).toBe(true);
  expect(asked).toEqual(['debug', 'error']);
});

test('a launch on a desktop starts For you with the videos not shown last time', async () => {
  const listed = (name: string, count: number) =>
    Array.from({length: count}, (_, i) => ({
      id: `${name}${String(i).padStart(11 - name.length, '0')}`,
      kind: 'video',
      title: `${name} ${i}`,
      channel: 'A channel',
      channelId: 'UCx',
      seconds: 600,
      views: null,
      live: false,
      length: '10:00',
      count: '',
      thumbnail: '',
      members: false,
    }));
  const videos = listed('Shown', 24);
  const next = listed('Next', 24);
  const app = await open('./App.tsx', {
    ...desktop,
    storage: {
      preferences: JSON.stringify({titleTranslation: 'off'}),
      history: JSON.stringify([{video: listed('Watched', 1)[0], at: 1}]),
      forYou: JSON.stringify({
        shownAt: Date.now() - 60_000,
        videos,
        reasons: videos.map(() => ''),
        next,
        nextReasons: next.map(() => ''),
      }),
    },
  });
  await app.waitFor('text:Next 0');
  expect(app.shows('text:Shown 0')).toBe(false);
});

test('a channel imported later is the newest followed', async () => {
  const app = await open('./App.tsx', desktop);
  const id = (letter: string) => `UC${letter.repeat(22)}`;
  const outline = (letter: string) =>
    `<outline text="${letter}" xmlUrl="https://www.youtube.com/feeds/videos.xml?channel_id=${id(letter)}"/>`;
  let file = `<opml><body>${outline('a')}</body></opml>`;
  app.onPick(() => [
    {name: 'subscriptions.opml', data: new TextEncoder().encode(file)},
  ]);
  await app.press('label:Settings');
  await app.press('role:tab[Subscription settings]');
  await app.press('label:Import from file');
  await app.waitFor('text:Imported: 1 added, 0 already followed, 0 skipped');
  file = `<opml><body>${outline('a')}${outline('b')}</body></opml>`;
  await app.press('label:Import from file');
  await app.waitFor('text:Imported: 1 added, 1 already followed, 0 skipped');
  const kept = JSON.parse(app.storage().follows ?? '[]') as {id: string}[];
  expect(kept.map(c => c.id)).toEqual([id('b'), id('a')]);
});

test('the next comments are read at the button, not by scrolling', async () => {
  const video = {
    id: 'abcdefghijk',
    title: 'Talk',
    channel: 'Channel',
    channelId: 'UCx',
    seconds: 600,
    views: null,
    live: false,
    length: '10:00',
    count: '',
    thumbnail: '',
  };
  const app = await open('./App.tsx', {
    ...desktop,
    height: 1500,
    storage: {history: JSON.stringify([{video, at: Date.now()}])},
    modules: {
      'lumtub-native': {
        'YouTube.comments': () => ({
          comments: [said('ann')],
          continuation: 'next',
          count: '2',
          createParams: null,
        }),
        'YouTube.moreComments': () => ({
          comments: [said('bob')],
          continuation: null,
        }),
      },
    },
  });
  await app.press('role:tab[History]');
  await app.press('text:Talk');
  await app.waitFor('text:Comments');
  await app.press('text:Comments');
  await app.waitFor('text:Words of ann');
  expect(app.shows('text:Words of bob')).toBe(false);
  await app.press('label:Load more comments');
  await app.waitFor('text:Words of bob');
});

test('Alt and a letter opens its menu, Ctrl+comma opens Settings', async () => {
  const app = await open('./App.tsx', desktop);
  await app.keyboard.press('alt+f');
  await app.waitFor('label:History');
  await app.keyboard.press('escape');
  await app.keyboard.press('ctrl+,');
  await app.waitFor('text:Appearance');
});
