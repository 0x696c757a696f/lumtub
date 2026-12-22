// A `press: ripple` skin (paper) draws Flutter's `InkRipple`: run with
// `nsh test ripple.test.tsx`.
import {expect, open, test} from 'nsh/test';
import {rippleCircle} from '../src/ui/Ripple';

const desktop = {platform: 'windows', width: 1100, height: 720} as const;

test('the ripple grows from 30% of half the diagonal to 5 points past it', () => {
  const circle = rippleCircle({width: 60, height: 80});
  expect(circle.diameter).toBe(110);
  expect(Math.round(circle.from * circle.diameter)).toBe(30);
});

test('controls drawn for the ripple still take presses', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {skin: 'paper'},
  });
  await app.waitFor('role:tab[Home]');
  const home = app.texts();
  await app.press('role:tab[History]');
  expect(app.texts()).not.toEqual(home);
});

test('a ripple skin keeps a checkbox ticking and a menu trigger opening', async () => {
  const app = await open('../App.tsx', {
    ...desktop,
    storage: {skin: 'paper'},
  });
  await app.press('label:Settings');
  await app.press('role:tab[YouTube extras]');
  await app.press('role:button[SponsorBlock]');
  await app.press('role:switch[Enable SponsorBlock]');
  await app.press('role:checkbox[Intro]');
  await app.press('role:button[Back]');
  await app.waitFor('text:On · Skipping 4 segment types, click to configure');
  await app.press('role:tab[Appearance]');
  await app.press('label:App font');
  await app.press('role:combobox[Font]');
  await app.waitFor('role:option[System default]');
});
