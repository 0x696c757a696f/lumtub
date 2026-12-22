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
