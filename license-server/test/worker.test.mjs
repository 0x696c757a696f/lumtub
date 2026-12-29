// node --test license-server/test: the worker against in-memory KV and
// Durable Objects, with a key made for the test.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const ed448Url = new URL('../node_modules/@noble/curves/ed448.js', import.meta.url);
const { ed448 } = await import(ed448Url);

const keys = crypto.generateKeyPairSync('ed25519');
const raw = keys.publicKey.export({ format: 'der', type: 'spki' }).subarray(-32);
const licenseKey = keys.privateKey.export({ format: 'der', type: 'pkcs8' });
// The Ed448 key as the worker and the learning packs workflow derive it.
const secret448 = new Uint8Array(crypto.hkdfSync('sha512', licenseKey.subarray(-32), Buffer.alloc(0), 'lumtub license ed448 v1', 57));
const raw448 = ed448.getPublicKey(secret448);
const source = fs.readFileSync(new URL('../worker.js', import.meta.url), 'utf8')
  .replace("import revokedList from './revoked.txt';", "const revokedList = '';")
  .replace("from '@noble/curves/ed448.js';", `from '${ed448Url.href}';`)
  .replace(/const PUBLIC_KEY = new Uint8Array\(\[[^\]]*\]\);/, `const PUBLIC_KEY = new Uint8Array([${[...raw].join(',')}]);`)
  .replace(/const PUBLIC_KEY_448 = new Uint8Array\(\[[^\]]*\]\);/, `const PUBLIC_KEY_448 = new Uint8Array([${[...raw448].join(',')}]);`);
const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'worker-')), 'worker.mjs');
fs.writeFileSync(file, source);
const worker = await import(file);

function makeEnv() {
  const kv = new Map();
  const objects = new Map();
  const env = {
    LICENSE_KEY: licenseKey.toString('base64'),
    KOFI_TOKEN: 'token',
    LICENSES: { get: async (k) => kv.get(k) ?? null, put: async (k, v) => { kv.set(k, v); } },
    SLOTS: {
      idFromName: (name) => name,
      get: (name) => {
        if (!objects.has(name)) {
          const storage = new Map();
          objects.set(name, new worker.Slots({
            storage: { get: async (k) => structuredClone(storage.get(k)), put: async (k, v) => { storage.set(k, structuredClone(v)); } },
            blockConcurrencyWhile: (f) => f(),
            raw: storage,
          }, env));
        }
        const object = objects.get(name);
        return { fetch: (url, init) => object.fetch(new Request(url, init)) };
      },
    },
  };
  return { env, kv, objects };
}

let ip = 0;
async function call(env, pathname, body) {
  // A new address each time, so the per-minute limit stays out of the way.
  const headers = { 'cf-connecting-ip': `10.0.0.${ip++ % 250}` };
  const init = body instanceof FormData ? { method: 'POST', body, headers } : { method: 'POST', body: JSON.stringify(body), headers: { ...headers, 'content-type': 'application/json' } };
  const response = await worker.default.fetch(new Request(`https://w${pathname}`, init), env);
  return [response.status, await response.json()];
}

async function buy(env, order, email, amount = '12.00') {
  const form = new FormData();
  form.set('data', JSON.stringify({ verification_token: 'token', type: 'Shop Order', kofi_transaction_id: order, email, amount, currency: 'EUR', timestamp: new Date().toISOString(), shop_items: [{ direct_link_code: '8b2e7ff0b9' }] }));
  const [status] = await call(env, '/kofi', form);
  assert.equal(status, 200);
}

const claim = (env, order, email, extra = {}) => call(env, '/claim', { source: 'kofi', order, email, consent: 'digital-content-v1', ...extra });
const idOf = (code) => crypto.createHash('sha256').update(code).digest('hex').slice(0, 32);

// Moves every order on a list back by [days], as if time had passed.
function age(objects, id, days) {
  const storage = objects.get(id).state.raw;
  const list = storage.get('referrals');
  for (const e of list) e.at = new Date(Date.parse(e.at) - days * 86400000).toISOString().slice(0, 10);
}

test('a referred order counts after the hold, and only once', async () => {
  const { env, objects } = makeEnv();
  await buy(env, 'a1', 'anna@example.com');
  const [, anna] = await claim(env, 'a1', 'anna@example.com');
  const [status, mine] = await call(env, '/referral', { code: anna.code });
  assert.equal(status, 200);
  assert.match(mine.ref, /^[2-9A-HJ-NP-Z]{6}$/);
  assert.equal((await call(env, '/referral/check', { ref: mine.ref.toLowerCase() }))[1].ok, true);
  assert.equal((await call(env, '/referral/check', { ref: 'ZZZZZZ' }))[1].ok, false);

  await buy(env, 'b1', 'bert@example.com');
  const [, bert] = await claim(env, 'b1', 'bert@example.com', { ref: mine.ref });
  assert.equal(bert.referral, 'ok');
  // Claiming again on a new computer does not count the order twice.
  assert.equal((await claim(env, 'b1', 'bert@example.com', { ref: mine.ref }))[1].referral, 'already');

  let [, list] = await call(env, '/referral', { code: anna.code });
  assert.equal(list.pending, 1);
  assert.equal(list.confirmed, 0);
  assert.deepEqual(list.waiting, { EUR: 3.6 });
  assert.equal(JSON.stringify(list).includes('bert'), false);

  age(objects, idOf(anna.code), 15);
  [, list] = await call(env, '/referral', { code: anna.code });
  assert.equal(list.confirmed, 1);
  assert.deepEqual(list.earned, { EUR: 3.6 });
});

test('a buyer cannot refer themselves', async () => {
  const { env } = makeEnv();
  await buy(env, 'a1', 'anna@example.com');
  const [, anna] = await claim(env, 'a1', 'anna@example.com');
  const [, mine] = await call(env, '/referral', { code: anna.code });
  // Same email, second order.
  await buy(env, 'a2', 'anna@example.com');
  assert.equal((await claim(env, 'a2', 'anna@example.com', { ref: mine.ref }))[1].referral, 'self');
  // Other email, but from a device the referrer's code is on.
  const device = 'ab'.repeat(16);
  assert.equal((await call(env, '/activate', { code: anna.code, device, label: 'PC' }))[0], 200);
  await buy(env, 'a3', 'other@example.com');
  assert.equal((await claim(env, 'a3', 'other@example.com', { ref: mine.ref, device }))[1].referral, 'self');
  // The code's own referral code on its own order.
  assert.equal((await claim(env, 'a1', 'anna@example.com', { ref: mine.ref }))[1].referral, 'self');
});

test('a refunded order never counts', async () => {
  const { env, kv, objects } = makeEnv();
  await buy(env, 'a1', 'anna@example.com');
  const [, anna] = await claim(env, 'a1', 'anna@example.com');
  const [, mine] = await call(env, '/referral', { code: anna.code });
  await buy(env, 'b1', 'bert@example.com');
  const [, bert] = await claim(env, 'b1', 'bert@example.com', { ref: mine.ref });
  kv.set(`revoked:${idOf(bert.code)}`, 'refunded 2026-11-28');
  age(objects, idOf(anna.code), 15);
  const [, list] = await call(env, '/referral', { code: anna.code });
  assert.equal(list.confirmed, 0);
  assert.equal(list.pending, 0);
  assert.equal(list.orders[0].state, 'void');
});

test('an unknown or stopped referral code gives nothing', async () => {
  const { env, kv } = makeEnv();
  await buy(env, 'a1', 'anna@example.com');
  const [, anna] = await claim(env, 'a1', 'anna@example.com');
  const [, mine] = await call(env, '/referral', { code: anna.code });
  kv.set(`revoked:${idOf(anna.code)}`, 'refunded 2026-11-28');
  await buy(env, 'b1', 'bert@example.com');
  assert.equal((await claim(env, 'b1', 'bert@example.com', { ref: mine.ref }))[1].referral, 'unknown');
  assert.equal((await call(env, '/referral/check', { ref: mine.ref }))[1].ok, false);
});

test('a two-person pack gives two codes, stopped together', async () => {
  const { env, kv } = makeEnv();
  env.KOFI_DUO_ITEM = 'duo1';
  const form = new FormData();
  form.set('data', JSON.stringify({ verification_token: 'token', type: 'Shop Order', kofi_transaction_id: 'd1', email: 'duo@example.com', amount: '20.00', currency: 'EUR', timestamp: new Date().toISOString(), shop_items: [{ direct_link_code: 'duo1', quantity: 1 }] }));
  assert.equal((await call(env, '/kofi', form))[0], 200);
  const [status, answer] = await claim(env, 'd1', 'duo@example.com');
  assert.equal(status, 200);
  assert.equal(answer.extra.length, 1);
  assert.notEqual(answer.extra[0], answer.code);
  // The same codes again on a second claim.
  const [, again] = await claim(env, 'd1', 'duo@example.com');
  assert.deepEqual([again.code, ...again.extra], [answer.code, ...answer.extra]);
  // Each works on its own devices.
  for (const code of [answer.code, answer.extra[0]]) {
    assert.equal((await call(env, '/activate', { code, device: 'cd'.repeat(16), label: 'PC' }))[0], 200);
  }
  // A single pack gives one.
  await buy(env, 's1', 'one@example.com');
  assert.deepEqual((await claim(env, 's1', 'one@example.com'))[1].extra, []);
  // Other items give nothing.
  const other = new FormData();
  other.set('data', JSON.stringify({ verification_token: 'token', type: 'Shop Order', kofi_transaction_id: 'x1', email: 'x@example.com', shop_items: [{ direct_link_code: 'zzz' }] }));
  assert.equal((await call(env, '/kofi', other))[1].ignored, true);
  void kv;
});

const fromB64url = (text) => Buffer.from(text, 'base64url');
const signedPart = (text, context) => {
  const [payload, signature] = text.slice(4).split('.').map(fromB64url);
  return { message: Buffer.concat([Buffer.from(context), payload]), signature, payload };
};

test('new codes and receipts are Ed448; older Ed25519 codes still work', async () => {
  const { env } = makeEnv();
  await buy(env, 'a1', 'anna@example.com');
  const [, anna] = await claim(env, 'a1', 'anna@example.com');
  assert.match(anna.code, /^LT2\./);
  const code = signedPart(anna.code, 'lumtub-license-v2\n');
  assert.equal(code.signature.length, 114);
  assert.equal(ed448.verify(code.signature, code.message, raw448), true);

  const device = 'ab'.repeat(16);
  const [status, answer] = await call(env, '/activate', { code: anna.code, device, label: 'PC' });
  assert.equal(status, 200);
  const receipt2 = signedPart(answer.receipt2, 'lumtub-activation-v2\n');
  assert.match(answer.receipt2, /^LA2\./);
  assert.equal(ed448.verify(receipt2.signature, receipt2.message, raw448), true);
  assert.equal(JSON.parse(receipt2.payload).v, device);
  // The Ed25519 receipt is still there for older versions.
  const receipt = signedPart(answer.receipt, 'lumtub-activation-v1\n');
  assert.match(answer.receipt, /^LA1\./);
  assert.equal(crypto.verify(null, receipt.message, keys.publicKey, receipt.signature), true);

  // An LT1 code made by the signing page before.
  const payload = Buffer.from(JSON.stringify({ n: 'Old Buyer', p: 'learn', d: '2026-11-21' }));
  const older = `LT1.${payload.toString('base64url')}.${crypto.sign(null, Buffer.concat([Buffer.from('lumtub-license-v1\n'), payload]), keys.privateKey).toString('base64url')}`;
  assert.equal((await call(env, '/activate', { code: older, device, label: 'PC' }))[0], 200);
  // Changed, or with the wrong algorithm's prefix: refused.
  assert.equal((await call(env, '/activate', { code: older.replace('LT1.', 'LT2.'), device, label: 'PC' }))[0], 400);
  assert.equal((await call(env, '/activate', { code: anna.code.replace('LT2.', 'LT1.'), device, label: 'PC' }))[0], 400);
  const forged = anna.code.slice(0, -3) + (anna.code.endsWith('AAA') ? 'BAA' : 'AAA');
  assert.equal((await call(env, '/activate', { code: forged, device, label: 'PC' }))[0], 400);
});

test('the worker and the app hold the same Ed448 public key', () => {
  const numbers = (text, pattern) => text.match(pattern)[1].split(',').map((n) => n.trim()).filter(Boolean).map(Number);
  const worker = fs.readFileSync(new URL('../worker.js', import.meta.url), 'utf8');
  const app = fs.readFileSync(new URL('../../nsh-shell/ext/lumtub-native/src/learning_license.rs', import.meta.url), 'utf8');
  const inWorker = numbers(worker.replace(/\/\/.*$/gm, ''), /const PUBLIC_KEY_448 = new Uint8Array\(\[([^\]]*)\]\);/);
  const inApp = numbers(app.replace(/\/\/.*$/gm, ''), /const KEY_448: \[u8; 57\] = \[([^\]]*)\];/);
  assert.equal(inWorker.length, 57);
  assert.deepEqual(inApp, inWorker);
});
