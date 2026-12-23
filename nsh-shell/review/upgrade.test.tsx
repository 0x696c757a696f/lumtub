// What upgrade-data.json holds, once the released Flutter app had it, at this
// app's first start on the same data folder (run by ci/upgrade.sh).
import {expect, open, test} from 'nsh/test';

const window = {width: 1280, height: 800} as const;
const CHANNEL = 'UC0000000000000000000000';

test('the data and settings of the released app are here', async () => {
  const app = await open('../App.tsx', window);
  await app.waitUntil(() => app.storage().flutterLibrary !== undefined, {
    timeout: 20000,
  });
  const kept = (key: string) => JSON.parse(app.storage()[key] ?? 'null');
  const ids = (list: {id: string}[]) => list.map(entry => entry.id);

  const history = kept('history') as {video: {id: string}; at: number}[];
  expect(ids(history.map(entry => entry.video))).toEqual([
    'aaaaaaaaaaa',
    'bbbbbbbbbbb',
  ]);
  expect(history[0]!.at).toBe(Date.parse('2026-12-20T10:00:00Z'));
  expect(kept('progress')).toEqual([['aaaaaaaaaaa', [120, 600]]]);
  expect(ids(kept('follows'))).toEqual([CHANNEL]);
  expect(kept('groups')).toEqual([{name: 'News', channels: [CHANNEL]}]);
  const playlists = kept('playlists') as {id: string; items: {id: string}[]}[];
  expect(playlists.map(list => [list.id, ...ids(list.items)])).toEqual([
    ['favorites', 'ccccccccccc'],
    ['watch-later', 'ddddddddddd'],
    ['list-1', 'eeeeeeeeeee'],
  ]);
  expect(kept('searches')).toEqual(['one', 'two']);
  expect(kept('notInterested')).toEqual({
    videos: ['fffffffffff'],
    channels: ['name:Loud', 'name:Loud'],
  });
  expect(kept('channelPlayback')).toEqual({[CHANNEL]: {rate: 1.5, volume: 80}});

  expect(app.storage().skin).toBe('aero');
  expect(app.storage().language).toBe('en');
  expect(kept('themeMode').mode).toBe('dark');
  expect(kept('looks').textScale).toBe(1.1);
  expect(kept('filters').blockedKeywords).toEqual(['spoiler']);
  const preferences = kept('preferences');
  expect(preferences.autoPlay).toBe(false);
  expect(preferences.seekSeconds).toBe(15);
  expect(preferences.defaultQuality).toBe(1440);
  expect(preferences.defaultSpeed).toBe(1.25);
  expect(preferences.sponsorBlock).toBe(true);

  // The files both apps keep.
  await app.press('text:History');
  await app.waitFor('text:Watched last');
  await app.press('text:Downloads');
  await app.waitFor('text:Downloaded');
  await app.press('text:Learning');
  await app.waitFor('text:sweat');
});
