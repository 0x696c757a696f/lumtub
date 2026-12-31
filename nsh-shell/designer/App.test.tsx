// `nsh test`: the designer headless, with the browser page's part played by
// the test and one small skin in place of the built-in ones.
import {expect, open, test} from 'nsh/test';

const SKIN = JSON.stringify({
  lumtubSkin: 1,
  id: 'trial',
  name: 'Trial',
  brightness: 'auto',
  colors: {page: '#ffffff', text: '#111111', accent: '#0a6e53'},
  overrides: {dark: {colors: {page: '#101010', text: '#f0f0f0'}}},
});

const FAINT = JSON.stringify({
  lumtubSkin: 1,
  id: 'faint',
  name: 'Faint',
  brightness: 'light',
  colors: {page: '#ffffff', text: '#dddddd', accent: '#0a6e53'},
});

function designer(query = '', saved: {text?: string} = {}) {
  return open('./App.tsx', {
    width: 1280,
    height: 800,
    network: {
      'https://lumtub.app/skin-preview/skins/mint/skin.jsonc': {body: SKIN},
      'https://lumtub.app/skin-preview/skins/faint/skin.jsonc': {body: FAINT},
    },
    host: {
      handlers: {
        'page.address': {query, skins: 'https://lumtub.app/skin-preview/skins/'},
        'page.save': (data: {text: string}) => {
          saved.text = data.text;
          return true;
        },
      },
    },
  });
}

test('opens the first skin and says it passes', async () => {
  const app = await designer();
  await app.waitFor('The skin passes the check');
  expect(app.shows('role:radio[Desktop]')).toBe(true);
  expect(app.shows('Editing the light side. Turn Dark on to edit the dark side.')).toBe(true);
});

test('the address chooses the skin, and the check tells what is wrong', async () => {
  const app = await designer('?skin=faint');
  await app.waitFor('1 warning to fix');
  expect(app.shows('• colors.text: 1.4:1 against its background, needs 4.5:1')).toBe(true);
});

test('a switch of the Design panel rewrites the file that is saved', async () => {
  const saved: {text?: string} = {};
  const app = await designer('', saved);
  await app.waitFor('The skin passes the check');
  await app.press('role:button[Window]');
  await app.waitFor('role:switch[Glass (users can make parts clearer)]');
  await app.press('role:switch[Glass (users can make parts clearer)]');
  await app.press('role:button[Save skin.jsonc]');
  await app.waitUntil(() => saved.text !== undefined);
  expect(JSON.parse(saved.text ?? '{}').window).toEqual({glass: true});
});

test('the dark side is edited in its override', async () => {
  const saved: {text?: string} = {};
  const app = await designer('?side=dark', saved);
  await app.waitFor('Editing the dark side (overrides.dark). Turn Dark off to edit the light side.');
  await app.press('role:button[Leave Page to Lumtub]');
  await app.press('role:button[Save skin.jsonc]');
  await app.waitUntil(() => saved.text !== undefined);
  const skin = JSON.parse(saved.text ?? '{}');
  expect(skin.colors.page).toBe('#ffffff');
  expect(skin.overrides.dark.colors).toEqual({text: '#f0f0f0'});
});

test('a name just typed is in the file saved', async () => {
  const saved: {text?: string} = {};
  const app = await designer('', saved);
  await app.waitFor('The skin passes the check');
  await app.type('label:Name', ' two');
  await app.press('role:button[Save skin.jsonc]');
  await app.waitUntil(() => saved.text !== undefined);
  expect(JSON.parse(saved.text ?? '{}').name).toBe('Trial two');
});
