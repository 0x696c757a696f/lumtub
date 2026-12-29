// Lumtub learning pack license server, a Cloudflare Worker.
//
// POST /kofi   Ko-fi's webhook: a paid shop order is remembered by its
//              transaction id and the buyer's email.
// POST /polar  Polar's webhook, signed as Standard Webhooks: order.paid
//              remembers the order by its id and the buyer's email (the
//              same order again changes nothing); order.refunded, once
//              refunded in full, stops its code.
// POST /creem  Creem's webhook, signed in creem-signature (HMAC-SHA256 hex
//              of the raw body): checkout.completed remembers the order by
//              its id and the buyer's email; refund.created, for the whole
//              amount paid, or dispute.created, stops its code.
// POST /claim  {source: "kofi", "polar" or "creem", order, email, consent} or {source:
//              "afdian", order, consent} (Ko-fi's order is the transaction
//              id on the buyer's receipt) returns {code, consented} for a
//              paid order, or {error}. [consent] is the version of the
//              statement the buyer ticked: that the pack is supplied now and
//              the 14-day right of withdrawal ends with that (EU directive
//              2011/83 art. 16(m), Codice del consumo art. 59). The first
//              consent of each order is kept with its time.
//              A two-person pack's order (KOFI_DUO_ITEM, AFDIAN_DUO_PLANS)
//              also gets {extra}: the second code, its own license, for
//              the buyer to pass on.
//              With {ref} (a friend's referral code) and {device}, the
//              order goes on that friend's list; {referral} in the answer
//              says how that went (see refer).
// POST /referral {code} returns the code's referral code and the orders
//              it referred: {ref, pending, confirmed, earned, waiting,
//              orders}. POST /referral/check {ref} says whether a
//              referral code is real, for a referred friend's longer trial.
//
// POST /activate {code, device, label} records a device for a code (at
//              most the code's device limit) and returns {receipt, receipt2,
//              devices}: a signed receipt that the code is active on that
//              device, which the app keeps and asks again for every 30 days
//              (receipt2 is Ed448, LA2; receipt is Ed25519, LA1, for
//              versions before December 2026). {error:
//              "revoked"} for a code in revoked.txt, {error: "devices",
//              devices} when the code is on as many devices as allowed.
// POST /deactivate {code, device} removes a device from a code's list;
//              whoever holds the code can, so a buyer frees a slot alone.
//
// 爱发电 orders are checked with 爱发电's own API when claimed, so they
// need no webhook; a Polar order whose webhook never came is looked up
// with Polar's API when POLAR_TOKEN is set, so a paid order is never
// left without its code. Claiming again gives the same code, which is
// how a buyer recovers it on a new computer.
//
// Each code's devices live in its own Durable Object (Slots), which
// handles one request at a time, so two activations at once can never
// both take the last slot. New codes are Ed448-signed (LT2), with a key
// derived from LICENSE_KEY by HKDF-SHA-512, since 256-bit curves are no
// longer trusted alone; the Ed25519 codes made before (LT1, and those of
// the signing page) are still taken. The app checks them offline.
//
// Secrets (wrangler secret put): LICENSE_KEY (the PKCS#8 private key in
// base64), KOFI_TOKEN (Ko-fi › Webhooks › verification token),
// AFDIAN_USER_ID and AFDIAN_TOKEN (爱发电 › 开发者). Optional vars:
// KOFI_ITEM (the shop item's code, to count only that item) and
// AFDIAN_PLANS (comma-separated plan ids that count). Polar: the secret
// POLAR_WEBHOOK_SECRET (Polar › Settings › Webhooks), optionally the
// secret POLAR_TOKEN (an organization access token with orders:read) and
// the var POLAR_PRODUCTS (comma-separated product ids that count). Creem:
// the secret CREEM_WEBHOOK_SECRET (Creem › Developers › Webhook) and
// optionally the var CREEM_PRODUCTS (comma-separated product ids). Its
// success URL can be https://<this worker>/creem/thanks, which shows the
// buyer the order id.

// Words read aloud: the secrets AZURE_TTS_KEY and AZURE_TTS_REGION (an
// Azure Speech resource), or else GOOGLE_TTS_KEY (Google Cloud
// Text-to-Speech). Each word is made once and then served from the
// cache; new words are capped per device and in all per day, so the cost
// stays within Azure's free monthly allowance.

import { ed448 } from '@noble/curves/ed448.js';
import revokedList from './revoked.txt';

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === 'OPTIONS') return reply(null, 204);
    try {
      if (request.method === 'POST' && url.pathname === '/kofi') return await kofi(request, env);
      if (request.method === 'POST' && url.pathname === '/polar') return await polar(request, env);
      if (request.method === 'POST' && url.pathname === '/creem') return await creem(request, env);
      if (request.method === 'POST' && url.pathname === '/claim') return await claim(request, env);
      if (request.method === 'POST' && url.pathname === '/activate') return await activate(request, env);
      if (request.method === 'POST' && url.pathname === '/deactivate') return await deactivate(request, env);
      if (request.method === 'POST' && url.pathname === '/referral') return await referral(request, env);
      if (request.method === 'POST' && url.pathname === '/referral/check') return await referralCheck(request, env);
      if (request.method === 'POST' && url.pathname === '/speak') return await speak(request, env);
      if (request.method === 'GET' && url.pathname === '/') return reply({ ok: true });
      if (request.method === 'GET' && url.pathname === '/kofi/status') return reply({ token: Boolean(env.KOFI_TOKEN), item: clean(env.KOFI_ITEM) || KOFI_LEARNING_ITEM, last: JSON.parse((await env.LICENSES.get('kofi:last-verified')) || 'null') });
      if (request.method === 'GET' && url.pathname === '/polar/thanks') return await polarThanks(url, env);
      if (request.method === 'GET' && url.pathname === '/creem/thanks') return await creemThanks(url, env);
      return reply({ error: 'not found' }, 404);
    } catch (e) {
      console.log('error', e && e.stack || e);
      return reply({ error: 'server error' }, 500);
    }
  },
};

function reply(body, status = 200) {
  return new Response(body === null ? null : JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json; charset=utf-8', 'access-control-allow-origin': '*', 'access-control-allow-headers': 'content-type' },
  });
}

const sha256 = async (text) => hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)));
const hex = (buffer) => [...new Uint8Array(buffer)].map((b) => b.toString(16).padStart(2, '0')).join('');
const clean = (text) => String(text ?? '').trim();

// The statement the app shows beside the box the buyer ticks; a new
// wording gets a new version, and old ones stay accepted.
const CONSENTS = ['digital-content-v1'];

const KOFI_LEARNING_ITEM = '8b2e7ff0b9';

// Codes one order can give (a two-person pack bought several times).
const MAX_SEATS = 10;

async function kofi(request, env) {
  const form = await request.formData();
  const data = JSON.parse(form.get('data') || '{}');
  if (!env.KOFI_TOKEN || data.verification_token !== env.KOFI_TOKEN) return reply({ error: 'bad token' }, 403);
  // When Ko-fi last got through, for GET /kofi/status (its test button
  // sends a donation, which gives no code).
  await env.LICENSES.put('kofi:last-verified', JSON.stringify({ at: new Date().toISOString(), type: clean(data.type) }));
  const items = Array.isArray(data.shop_items) ? data.shop_items : [];
  // Only the learning pack's shop item (ko-fi.com/s/<code>) gives a code.
  const item = clean(env.KOFI_ITEM) || KOFI_LEARNING_ITEM;
  // The two-person pack (KOFI_DUO_ITEM) gives a second code to pass on.
  const duo = clean(env.KOFI_DUO_ITEM);
  const seatsOf = (i) => {
    const code = clean(i.direct_link_code);
    const each = code === item ? 1 : duo && code === duo ? 2 : 0;
    return each * Math.max(1, Math.floor(Number(i.quantity)) || 1);
  };
  const seats = data.type === 'Shop Order' ? Math.min(MAX_SEATS, items.reduce((n, i) => n + seatsOf(i), 0)) : 0;
  if (!seats) return reply({ ok: true, ignored: true });
  const order = clean(data.kofi_transaction_id).toLowerCase();
  if (!order) return reply({ error: 'no transaction id' }, 400);
  // Codes carry no personal name: the order's tail is enough to trace one.
  await env.LICENSES.put(`kofi:${order}`, JSON.stringify({
    name: `Ko-fi #${order.replace(/[^0-9a-z]/g, '').slice(-6)}`,
    email: await sha256(clean(data.email).toLowerCase()),
    date: clean(data.timestamp).slice(0, 10) || new Date().toISOString().slice(0, 10),
    amount: Number(data.amount) || 0,
    currency: clean(data.currency).toUpperCase(),
    seats,
  }));
  return reply({ ok: true });
}

const b64 = (bytes) => btoa(String.fromCharCode(...new Uint8Array(bytes)));

// Standard Webhooks: HMAC-SHA256 over "id.timestamp.body", base64, in
// webhook-signature as "v1,<signature>" (several may be listed). Polar
// signs with the secret's own bytes; a whsec_ secret in base64 is tried
// as well.
async function signedByPolar(request, body, secret) {
  const id = request.headers.get('webhook-id') || '';
  const timestamp = request.headers.get('webhook-timestamp') || '';
  const given = (request.headers.get('webhook-signature') || '').split(' ').map((s) => s.split(',')[1]).filter(Boolean);
  if (!id || !given.length || Math.abs(Date.now() / 1000 - Number(timestamp)) > 300) return false;
  const keys = [new TextEncoder().encode(secret)];
  try {
    keys.push(Uint8Array.from(atob(secret.replace(/^whsec_/, '')), (c) => c.charCodeAt(0)));
  } catch {
    // Not base64: the bytes as they are only.
  }
  const message = new TextEncoder().encode(`${id}.${timestamp}.${body}`);
  for (const raw of keys) {
    const key = await crypto.subtle.importKey('raw', raw, { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
    const expected = b64(await crypto.subtle.sign('HMAC', key, message));
    if (given.some((g) => g.length === expected.length && timingSafe(g, expected))) return true;
  }
  return false;
}

function timingSafe(a, b) {
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

async function polar(request, env) {
  const body = await request.text();
  if (!env.POLAR_WEBHOOK_SECRET || body.length > 200000 || !(await signedByPolar(request, body, env.POLAR_WEBHOOK_SECRET))) return reply({ error: 'bad signature' }, 403);
  const event = JSON.parse(body);
  if (event.type === 'order.refunded') return await polarRefund(event.data || {}, env);
  if (event.type !== 'order.paid') return reply({ ok: true, ignored: true });
  const saved = await rememberPolar(event.data || {}, env);
  return saved ? reply({ ok: true }) : reply({ ok: true, ignored: true });
}

const polarProduct = (data, env) => {
  const products = clean(env.POLAR_PRODUCTS).split(',').map(clean).filter(Boolean);
  return !products.length || products.includes(clean(data.product_id || data.product?.id));
};

// Keeps a paid Polar order; the same order twice writes the same record.
async function rememberPolar(data, env) {
  if (!polarProduct(data, env)) return null;
  const order = clean(data.id).toLowerCase();
  const email = clean(data.customer?.email || data.user?.email).toLowerCase();
  if (!order || !email) return null;
  // The page Polar sends the buyer to after paying shows the order id.
  const checkout = clean(data.checkout_id).toLowerCase();
  if (checkout) await env.LICENSES.put(`polar-checkout:${checkout}`, order, { expirationTtl: 60 * 60 * 24 * 30 });
  const saved = {
    name: `Polar #${order.replace(/[^0-9a-z]/g, '').slice(-6)}`,
    email: await sha256(email),
    date: clean(data.created_at).slice(0, 10) || new Date().toISOString().slice(0, 10),
  };
  await env.LICENSES.put(`polar:${order}`, JSON.stringify(saved));
  return saved;
}

// A full refund stops the order's code: no new claims, no activations,
// and devices that check in stop. A partial refund changes nothing.
async function polarRefund(data, env) {
  const order = clean(data.id).toLowerCase();
  if (!order || clean(data.status) !== 'refunded' || !polarProduct(data, env)) return reply({ ok: true, ignored: true });
  const today = new Date().toISOString().slice(0, 10);
  await env.LICENSES.put(`refunded:polar:${order}`, today);
  await revokeOrder(env, `code:polar:${order}`, `refunded ${today}`);
  return reply({ ok: true });
}

// Stops every code an order gave: the first at [key], the others of a
// two-person pack at [key]:2 and on.
async function revokeOrder(env, key, why) {
  for (let seat = 1; seat <= MAX_SEATS; seat++) {
    const code = await env.LICENSES.get(seat === 1 ? key : `${key}:${seat}`);
    if (!code) break;
    await env.LICENSES.put(`revoked:${(await sha256(code)).slice(0, 32)}`, why);
  }
}

// The order straight from Polar, for when its webhook did not arrive.
async function polarOrder(order, env) {
  if (!env.POLAR_TOKEN || !/^[0-9a-f-]{36}$/.test(order)) return null;
  const response = await fetch(`https://api.polar.sh/v1/orders/${order}`, { headers: { authorization: `Bearer ${env.POLAR_TOKEN}`, accept: 'application/json' } });
  if (response.status !== 200) return null;
  const data = await response.json().catch(() => null);
  if (!data || clean(data.status) !== 'paid') return null;
  return rememberPolar(data, env);
}

// Polar's success page (its success URL ends ?checkout_id={CHECKOUT_ID}):
// the order id to type into Lumtub. It may come a few seconds before the
// webhook, so the page looks again.
async function polarThanks(url, env) {
  const checkout = clean(url.searchParams.get('checkout_id')).toLowerCase();
  const order = /^[0-9a-z_-]{3,80}$/.test(checkout) ? await env.LICENSES.get(`polar-checkout:${checkout}`) : null;
  const safe = (order || '').replace(/[^0-9a-z-]/g, '');
  const html = `<!doctype html><html lang="zh"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
${safe ? '' : '<meta http-equiv="refresh" content="4">'}<title>Lumtub</title>
<style>body{font:16px/1.6 system-ui,sans-serif;max-width:560px;margin:48px auto;padding:0 16px;color:#222}code{font-size:15px;background:#f2f2f2;padding:4px 8px;border-radius:6px;user-select:all;word-break:break-all}</style></head><body>
<h1>Thank you · 谢谢支持</h1>
${safe ? `<p>Your order ID · 你的订单号：</p><p><code>${safe}</code></p>
<p>In Lumtub › Learning › <b>I bought it: unlock</b>, pick Polar and enter this order ID and the email you paid with.</p>
<p>在 Lumtub › 学习 › <b>我买了：解锁</b>，选 Polar，填这个订单号和付款用的邮箱。</p>` : '<p>Confirming your payment… · 正在确认付款…</p>'}
</body></html>`;
  return new Response(html, { headers: { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' } });
}

// Creem ------------------------------------------------------------------

// creem-signature: HMAC-SHA256 of the raw body with the webhook secret, in
// hex (docs.creem.io/code/webhooks).
async function signedByCreem(request, body, secret) {
  const given = clean(request.headers.get('creem-signature')).toLowerCase();
  if (!/^[0-9a-f]{64}$/.test(given)) return false;
  const key = await crypto.subtle.importKey('raw', new TextEncoder().encode(secret), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  return timingSafe(given, hex(await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(body))));
}

async function creem(request, env) {
  const body = await request.text();
  if (!env.CREEM_WEBHOOK_SECRET || body.length > 200000 || !(await signedByCreem(request, body, env.CREEM_WEBHOOK_SECRET))) return reply({ error: 'bad signature' }, 403);
  const event = JSON.parse(body);
  const object = event.object || {};
  if (event.eventType === 'refund.created') return await creemRefund(object, env);
  if (event.eventType === 'dispute.created') return await creemDispute(object, env);
  if (event.eventType !== 'checkout.completed') return reply({ ok: true, ignored: true });
  const saved = await rememberCreem(object, env);
  return saved ? reply({ ok: true }) : reply({ ok: true, ignored: true });
}

const idOf = (value) => clean(typeof value === 'object' && value !== null ? value.id : value);

const creemProduct = (id, env) => {
  const products = clean(env.CREEM_PRODUCTS).split(',').map(clean).filter(Boolean);
  return !products.length || products.includes(id);
};

// Keeps a paid Creem order from its completed checkout; the same order
// twice writes the same record.
async function rememberCreem(checkout, env) {
  const order = checkout.order || {};
  const id = clean(order.id).toLowerCase();
  const email = clean(checkout.customer?.email).toLowerCase();
  if (!id || !email || clean(order.status) !== 'paid' || !creemProduct(idOf(checkout.product) || idOf(order.product), env)) return null;
  const ch = clean(checkout.id).toLowerCase();
  if (ch) await env.LICENSES.put(`creem-checkout:${ch}`, id, { expirationTtl: 60 * 60 * 24 * 30 });
  const created = Number(order.created_at) ? new Date(Number(order.created_at)).toISOString() : clean(order.created_at);
  const saved = {
    name: `Creem #${id.replace(/^ord_/, '').replace(/[^0-9a-z]/g, '').slice(-6)}`,
    email: await sha256(email),
    date: created.slice(0, 10) || new Date().toISOString().slice(0, 10),
  };
  await env.LICENSES.put(`creem:${id}`, JSON.stringify(saved));
  return saved;
}

// A refund of everything paid stops the order's code, as with Polar; a
// partial refund changes nothing.
async function creemRefund(refund, env) {
  const transaction = refund.transaction || {};
  const order = idOf(transaction.order || refund.order).toLowerCase();
  const paid = Number(transaction.amount_paid);
  const refunded = Math.max(Number(refund.refund_amount) || 0, Number(transaction.refunded_amount) || 0);
  const full = clean(transaction.status) === 'refunded' || (paid > 0 && refunded >= paid);
  if (!order || clean(refund.status || 'succeeded') !== 'succeeded' || !full) return reply({ ok: true, ignored: true });
  const today = new Date().toISOString().slice(0, 10);
  await env.LICENSES.put(`refunded:creem:${order}`, today);
  await revokeOrder(env, `code:creem:${order}`, `refunded ${today}`);
  return reply({ ok: true });
}

// A chargeback stops the order's code too, until it is settled by hand
// (delete the revoked: and disputed: keys).
async function creemDispute(dispute, env) {
  const order = idOf(dispute.transaction?.order || dispute.order || dispute.checkout?.order).toLowerCase();
  if (!order) {
    console.log('creem dispute without an order', clean(dispute.id));
    return reply({ ok: true, ignored: true });
  }
  const today = new Date().toISOString().slice(0, 10);
  await env.LICENSES.put(`disputed:creem:${order}`, today);
  await env.LICENSES.put(`refunded:creem:${order}`, `disputed ${today}`);
  await revokeOrder(env, `code:creem:${order}`, `disputed ${today}`);
  return reply({ ok: true });
}

// Creem's success page: the order id to type into Lumtub, found from the
// checkout id Creem adds to the success URL (or its order_id), once the
// webhook has come.
async function creemThanks(url, env) {
  const checkout = clean(url.searchParams.get('checkout_id')).toLowerCase();
  let order = /^[0-9a-z_-]{3,80}$/.test(checkout) ? await env.LICENSES.get(`creem-checkout:${checkout}`) : null;
  const given = clean(url.searchParams.get('order_id')).toLowerCase();
  if (!order && /^ord_[0-9a-z]{3,60}$/.test(given) && await env.LICENSES.get(`creem:${given}`)) order = given;
  const safe = (order || '').replace(/[^0-9a-z_-]/g, '');
  const html = `<!doctype html><html lang="zh"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
${safe ? '' : '<meta http-equiv="refresh" content="4">'}<title>Lumtub</title>
<style>body{font:16px/1.6 system-ui,sans-serif;max-width:560px;margin:48px auto;padding:0 16px;color:#222}code{font-size:15px;background:#f2f2f2;padding:4px 8px;border-radius:6px;user-select:all;word-break:break-all}</style></head><body>
<h1>Thank you · 谢谢支持</h1>
${safe ? `<p>Your order ID · 你的订单号：</p><p><code>${safe}</code></p>
<p>In Lumtub › Learning › <b>I bought it: unlock</b>, pick Card (Creem) and enter this order ID and the email you paid with.</p>
<p>在 Lumtub › 学习 › <b>我买了：解锁</b>，选「银行卡（Creem）」，填这个订单号和付款用的邮箱。</p>` : '<p>Confirming your payment… · 正在确认付款…</p>'}
</body></html>`;
  return new Response(html, { headers: { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' } });
}

async function claim(request, env) {
  const ask = await request.json().catch(() => ({}));
  const source = clean(ask.source);
  const order = clean(ask.order).toLowerCase();
  const email = clean(ask.email).toLowerCase();
  if (!order || order.length > 80 || email.length > 200) return reply({ error: 'order' }, 400);
  const consent = clean(ask.consent);
  if (!CONSENTS.includes(consent)) return reply({ error: 'consent' }, 400);
  // A few tries a minute per address are plenty for a person.
  const ip = request.headers.get('cf-connecting-ip') || '';
  const slot = `tries:${ip}:${Math.floor(Date.now() / 60000)}`;
  const tries = Number(await env.LICENSES.get(slot)) || 0;
  if (tries >= 10) return reply({ error: 'busy' }, 429);
  await env.LICENSES.put(slot, String(tries + 1), { expirationTtl: 120 });

  let buyer;
  if (source === 'kofi' || source === 'polar' || source === 'creem') {
    // Both must match, so a known email alone gets nothing.
    let saved = JSON.parse((await env.LICENSES.get(`${source}:${order}`)) || 'null');
    if (!saved && source === 'polar') saved = await polarOrder(order, env);
    if (!saved || !email || saved.email !== await sha256(email)) return reply({ error: 'not found' }, 404);
    if (await env.LICENSES.get(`refunded:${source}:${order}`)) return reply({ error: 'refunded' }, 403);
    buyer = saved;
  } else if (source === 'afdian') {
    buyer = await afdianOrder(order, env);
    if (!buyer) return reply({ error: 'not found' }, 404);
  } else {
    return reply({ error: 'source' }, 400);
  }
  // The proof of consent: which statement, when, before the code went out.
  const consentKey = `consent:${source}:${order}`;
  let consented = JSON.parse((await env.LICENSES.get(consentKey)) || 'null');
  if (!consented) {
    consented = { version: consent, at: new Date().toISOString() };
    await env.LICENSES.put(consentKey, JSON.stringify(consented));
  }
  if (isRevoked(buyer.name, '')) return reply({ error: 'revoked' }, 403);
  const key = `code:${source}:${order}`;
  let code = await env.LICENSES.get(key);
  if (!code) {
    code = await sign(env, { n: buyer.name, p: 'learn', d: buyer.date, m: DEVICES_PER_CODE });
    await env.LICENSES.put(key, code);
  }
  // A two-person pack: the other codes, each its own license with its
  // own devices, for the buyer to pass on. They share the order's name,
  // so a refund or a line in revoked.txt stops them all.
  const extra = [];
  for (let seat = 2; seat <= Math.min(MAX_SEATS, Number(buyer.seats) || 1); seat++) {
    const seatKey = `${key}:${seat}`;
    let other = await env.LICENSES.get(seatKey);
    if (!other) {
      other = await sign(env, { n: buyer.name, p: 'learn', d: buyer.date, m: DEVICES_PER_CODE, s: seat });
      await env.LICENSES.put(seatKey, other);
    }
    extra.push(other);
  }
  const id = (await sha256(code)).slice(0, 32);
  // Who paid, as a hash, so a buyer cannot be their own referrer.
  const who = buyer.who || buyer.email || '';
  if (who && !(await env.LICENSES.get(`owner:${id}`))) await env.LICENSES.put(`owner:${id}`, JSON.stringify({ who }));
  const referral = ask.ref ? await refer(env, { ref: ask.ref, device: ask.device, source, order, buyer, id, who }) : undefined;
  return reply({ code, extra, name: buyer.name, consented: consented.at, referral });
}

// Referrals ------------------------------------------------------------
//
// Every code has a referral code of six letters and digits, made from its
// id. A friend who types it in Lumtub gets a longer trial; when they buy
// and claim their code with it, the order is put on the referrer's list.
// It counts once REFERRAL_HOLD_DAYS have passed without a refund. The
// list keeps no email, name or device of the friend: only the order's key
// (to see a refund), the friend's code id, what was paid and when.

const REFERRAL_LETTERS = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ';
const REFERRAL_SHARE = 0.3;
const REFERRAL_HOLD_DAYS = 14;
// An order can be put on a referrer's list this long after it was paid.
const REFERRAL_CLAIM_DAYS = 30;
// More a month than this are held for a person to look at.
const REFERRAL_MONTHLY = 20;
// What an order paid when its record has no amount (orders before
// amounts were kept).
const REFERRAL_PRICE = { afdian: [99, 'CNY'], kofi: [12, 'EUR'] };

const referralOf = async (id, offset = 0) => {
  const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`lumtub-referral-v1\n${id}`)));
  let out = '';
  for (let i = 0; i < 6; i++) out += REFERRAL_LETTERS[bytes[(offset + i) % bytes.length] & 31];
  return out;
};

const cleanReferral = (text) => clean(text).toUpperCase().replace(/[\s-]/g, '');
const isReferral = (text) => text.length === 6 && [...text].every((c) => REFERRAL_LETTERS.includes(c));

// The code's referral code, kept so it can be looked up; another code
// with the same six (one in about a billion) moves this one along.
async function referralCode(env, id) {
  const saved = await env.LICENSES.get(`refof:${id}`);
  if (saved) return saved;
  for (let offset = 0; offset < 32; offset++) {
    const ref = await referralOf(id, offset);
    const owner = await env.LICENSES.get(`ref:${ref}`);
    if (owner && owner !== id) continue;
    await env.LICENSES.put(`ref:${ref}`, id);
    await env.LICENSES.put(`refof:${id}`, ref);
    return ref;
  }
  throw new Error('no referral code left');
}

// The referrer's code id for [ref], or '' when it is unknown or stopped.
async function referrer(env, ref) {
  if (!isReferral(ref)) return '';
  const id = await env.LICENSES.get(`ref:${ref}`);
  if (!id || isRevoked('', id) || await env.LICENSES.get(`revoked:${id}`)) return '';
  return id;
}

const daysBefore = (day, days) => new Date(Date.parse(day) - days * 86400000).toISOString().slice(0, 10);

// Puts a claimed order on its referrer's list. Answers 'ok', 'held' (over
// the month's number, to be looked at), 'self', 'already', 'late' or
// 'unknown'.
async function refer(env, { ref, device, source, order, buyer, id, who }) {
  const referrerId = await referrer(env, cleanReferral(ref));
  if (!referrerId) return 'unknown';
  if (referrerId === id) return 'self';
  const owner = JSON.parse((await env.LICENSES.get(`owner:${referrerId}`)) || 'null');
  if (owner && who && owner.who === who) return 'self';
  const key = `${source}:${order}`;
  if (await env.LICENSES.get(`referred:${key}`)) return 'already';
  const today = new Date().toISOString().slice(0, 10);
  if ((buyer.date || today) < daysBefore(today, REFERRAL_CLAIM_DAYS)) return 'late';
  let [amount, currency] = REFERRAL_PRICE[source] || [0, 'EUR'];
  if (buyer.amount > 0 && buyer.currency) [amount, currency] = [buyer.amount, buyer.currency];
  const reward = Math.round(amount * REFERRAL_SHARE * 100) / 100;
  const cleanDevice = clean(device).toLowerCase();
  const answer = await slots(env, referrerId, {
    op: 'refer',
    entry: { key, buyer: id, name: buyer.name, amount, currency, reward, at: today },
    device: /^[0-9a-f]{32}$/.test(cleanDevice) ? cleanDevice : '',
    monthly: REFERRAL_MONTHLY,
  });
  if (answer.state === 'ok' || answer.state === 'held') await env.LICENSES.put(`referred:${key}`, referrerId);
  return answer.state;
}

// Whether an order on a list was refunded: true, false, or null when
// 爱发电 could not be asked now.
async function refunded(env, entry) {
  if (await env.LICENSES.get(`refunded:${entry.key}`)) return true;
  if (await env.LICENSES.get(`revoked:${entry.buyer}`) || isRevoked(entry.name, entry.buyer)) return true;
  if (entry.key.startsWith('afdian:')) {
    const still = await afdianOrder(entry.key.slice('afdian:'.length), env);
    if (still === null) return null;
    return still === false;
  }
  return false;
}

// Settles the orders past their hold, then answers the list as the
// referrer sees it.
async function referralList(env, id) {
  let answer = await slots(env, id, { op: 'referrals' });
  const due = daysBefore(new Date().toISOString().slice(0, 10), REFERRAL_HOLD_DAYS);
  const settled = [];
  for (const entry of answer.referrals) {
    if (entry.state !== 'pending' || entry.at > due) continue;
    const back = await refunded(env, entry);
    if (back !== null) settled.push({ key: entry.key, state: back ? 'void' : 'confirmed' });
  }
  if (settled.length) answer = await slots(env, id, { op: 'settle', settled });
  return answer.referrals;
}

const sums = (entries) => entries.reduce((all, e) => ({ ...all, [e.currency]: Math.round(((all[e.currency] || 0) + e.reward) * 100) / 100 }), {});

// POST /referral {code}: the code's referral code and its list.
async function referral(request, env) {
  if (await tooMany(request, env)) return reply({ error: 'busy' }, 429);
  const ask = await request.json().catch(() => ({}));
  const code = await checkCode(ask.code);
  if (!code) return reply({ error: 'code' }, 400);
  if (isRevoked(code.name, code.id) || await env.LICENSES.get(`revoked:${code.id}`)) return reply({ error: 'revoked' }, 403);
  const ref = await referralCode(env, code.id);
  const list = await referralList(env, code.id);
  const of = (...states) => list.filter((e) => states.includes(e.state));
  return reply({
    ref,
    share: REFERRAL_SHARE,
    holdDays: REFERRAL_HOLD_DAYS,
    pending: of('pending', 'held').length,
    confirmed: of('confirmed', 'requested', 'paid').length,
    earned: sums(of('confirmed', 'requested', 'paid')),
    waiting: sums(of('pending', 'held')),
    orders: list.map(({ at, state, reward, currency }) => ({ at, state, reward, currency })),
  });
}

// POST /referral/check {ref}: whether a friend's referral code is real,
// for the longer trial.
async function referralCheck(request, env) {
  if (await tooMany(request, env)) return reply({ error: 'busy' }, 429);
  const ask = await request.json().catch(() => ({}));
  return reply({ ok: Boolean(await referrer(env, cleanReferral(ask.ref))) });
}

// Devices --------------------------------------------------------------

// Devices a code works on, written into each code (field m). Codes with a
// lower m, issued for a few hours on 21 November 2026, get this many too.
const DEVICES_PER_CODE = 5;
const OLD_MAX_DEVICES = 5;

// The public half of LICENSE_KEY, as in the app (nsh-shell/ext/lumtub-native/src/learning_license.rs).
const PUBLIC_KEY = new Uint8Array([
  92, 203, 159, 16, 74, 151, 175, 115, 174, 26, 30, 150, 154, 75, 64, 178,
  245, 5, 87, 31, 181, 23, 50, 133, 133, 226, 91, 128, 111, 232, 16, 148,
]);

// revoked.txt: one code a line, by the name in it ("Polar #a1b2c3") or
// by its id (the first 32 hex digits of its SHA-256, which the app
// shows); a note can follow " # ", and a line starting with # is one.
const REVOKED = new Set(String(revokedList).split('\n').filter((l) => !l.trim().startsWith('#')).map((l) => l.split(' # ')[0].trim().toLowerCase()).filter(Boolean));
const isRevoked = (name, id) => REVOKED.has(clean(name).toLowerCase()) || (id !== '' && REVOKED.has(id));

const fromB64url = (text) => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - text.length % 4) % 4)), (c) => c.charCodeAt(0));

// The public half of the Ed448 key derived from LICENSE_KEY (ed448Key), as
// in the app.
const PUBLIC_KEY_448 = new Uint8Array([
  123, 185, 71, 88, 26, 230, 27, 94, 139, 36, 25, 242, 13, 10, 64, 1, 245, 47, 92,
  142, 107, 43, 150, 111, 246, 58, 249, 59, 102, 90, 94, 188, 251, 165, 72, 241, 128, 56,
  121, 64, 66, 6, 4, 5, 73, 72, 233, 77, 8, 110, 217, 74, 175, 26, 191, 72, 128,
]);

const withContext = (contextText, payload) => {
  const context = new TextEncoder().encode(contextText);
  const message = new Uint8Array(context.length + payload.length);
  message.set(context);
  message.set(payload, context.length);
  return message;
};

// The code's fields when [text] is a code signed with LICENSE_KEY: an LT2
// code (Ed448) or an older LT1 code (Ed25519).
async function checkCode(text) {
  const code = clean(text).replace(/\s/g, '');
  const newer = code.startsWith('LT2.');
  const parts = newer || code.startsWith('LT1.') ? code.slice(4).split('.') : [];
  if (parts.length !== 2 || code.length > 2000) return null;
  try {
    const payload = fromB64url(parts[0]);
    const signature = fromB64url(parts[1]);
    if (newer) {
      if (!ed448.verify(signature, withContext('lumtub-license-v2\n', payload), PUBLIC_KEY_448)) return null;
    } else {
      const key = await crypto.subtle.importKey('raw', PUBLIC_KEY, { name: 'Ed25519' }, false, ['verify']);
      if (!await crypto.subtle.verify({ name: 'Ed25519' }, key, signature, withContext('lumtub-license-v1\n', payload))) return null;
    }
    const fields = JSON.parse(new TextDecoder().decode(payload));
    if (fields?.p !== 'learn') return null;
    return { code, id: (await sha256(code)).slice(0, 32), name: clean(fields.n), max: Math.max(Number.isInteger(fields.m) && fields.m > 0 ? fields.m : OLD_MAX_DEVICES, DEVICES_PER_CODE) };
  } catch {
    return null;
  }
}

async function tooMany(request, env) {
  const ip = request.headers.get('cf-connecting-ip') || '';
  const slot = `tries:${ip}:${Math.floor(Date.now() / 60000)}`;
  const tries = Number(await env.LICENSES.get(slot)) || 0;
  if (tries >= 20) return true;
  await env.LICENSES.put(slot, String(tries + 1), { expirationTtl: 120 });
  return false;
}

const shown = (devices) => devices.map(({ id, label, seen }) => ({ id, label, seen }));

async function activate(request, env) {
  if (await tooMany(request, env)) return reply({ error: 'busy' }, 429);
  const ask = await request.json().catch(() => ({}));
  const device = clean(ask.device).toLowerCase();
  const label = clean(ask.label).slice(0, 80);
  if (!/^[0-9a-f]{32}$/.test(device)) return reply({ error: 'device' }, 400);
  const code = await checkCode(ask.code);
  if (!code) return reply({ error: 'code' }, 400);
  if (isRevoked(code.name, code.id)) return reply({ error: 'revoked' }, 403);
  const stopped = await env.LICENSES.get(`revoked:${code.id}`);
  if (stopped) return reply({ error: 'revoked', reason: stopped.startsWith('refunded') ? 'refunded' : 'other' }, 403);
  const today = new Date().toISOString().slice(0, 10);
  const answer = await slots(env, code.id, { op: 'add', device, label, today, max: code.max });
  if (!answer.ok) return reply({ error: 'devices', devices: shown(answer.devices), max: code.max }, 409);
  const fields = { c: code.id, v: device, t: today };
  const receipt = await signWith(env, fields, 'lumtub-activation-v1\n', 'LA1.');
  const receipt2 = await signWith448(env, fields, 'lumtub-activation-v2\n', 'LA2.');
  return reply({ receipt, receipt2, devices: shown(answer.devices), max: code.max });
}

async function deactivate(request, env) {
  if (await tooMany(request, env)) return reply({ error: 'busy' }, 429);
  const ask = await request.json().catch(() => ({}));
  const device = clean(ask.device).toLowerCase();
  const code = await checkCode(ask.code);
  if (!code) return reply({ error: 'code' }, 400);
  const answer = await slots(env, code.id, { op: 'remove', device });
  return reply({ devices: shown(answer.devices), max: code.max });
}

// One code's devices, changed one request at a time by its own Slots
// object.
async function slots(env, id, ask) {
  const stub = env.SLOTS.get(env.SLOTS.idFromName(id));
  const response = await stub.fetch('https://slots/', { method: 'POST', body: JSON.stringify({ ...ask, id }) });
  return response.json();
}

// A code's devices. A device not seen for 24 months is forgotten (the
// privacy notice says so), which also frees its slot; the order and its
// code stay, so the buyer can always get the code again.
export class Slots {
  constructor(state, env) {
    this.state = state;
    this.env = env;
  }

  async fetch(request) {
    const ask = await request.json();
    return this.state.blockConcurrencyWhile(async () => {
      if (['refer', 'referrals', 'settle'].includes(ask.op)) return this.referrals(ask);
      let devices = await this.state.storage.get('devices');
      // Codes activated before the devices moved here: their list once.
      if (devices === undefined) devices = JSON.parse((await this.env.LICENSES.get(`devices:${ask.id}`)) || '[]');
      const today = ask.today || new Date().toISOString().slice(0, 10);
      const cutoff = new Date(Date.parse(today) - 730 * 86400000).toISOString().slice(0, 10);
      devices = devices.filter((d) => (d.seen || d.added || today) >= cutoff);
      let ok = true;
      if (ask.op === 'remove') {
        devices = devices.filter((d) => d.id !== ask.device);
      } else {
        const known = devices.find((d) => d.id === ask.device);
        if (known) {
          known.seen = today;
          if (ask.label) known.label = ask.label;
        } else if (devices.length >= (ask.max || OLD_MAX_DEVICES)) {
          ok = false;
        } else {
          devices.push({ id: ask.device, label: ask.label, added: today, seen: today });
        }
      }
      await this.state.storage.put('devices', devices);
      return new Response(JSON.stringify({ ok, devices }), { headers: { 'content-type': 'application/json' } });
    });
  }

  // The orders this code referred, in the same object as its devices so
  // a friend's device can be told from the referrer's own.
  async referrals(ask) {
    const list = (await this.state.storage.get('referrals')) || [];
    let state = 'ok';
    if (ask.op === 'refer') {
      const devices = (await this.state.storage.get('devices')) || [];
      const month = ask.entry.at.slice(0, 7);
      if (ask.device && devices.some((d) => d.id === ask.device)) state = 'self';
      else if (list.some((e) => e.key === ask.entry.key)) state = 'already';
      else {
        if (list.filter((e) => e.at.slice(0, 7) === month && e.state !== 'void').length >= ask.monthly) state = 'held';
        list.push({ ...ask.entry, state: state === 'held' ? 'held' : 'pending' });
      }
    } else if (ask.op === 'settle') {
      for (const { key, state: settled } of ask.settled) {
        const entry = list.find((e) => e.key === key);
        if (entry && entry.state === 'pending') entry.state = settled;
      }
    }
    if (ask.op !== 'referrals') await this.state.storage.put('referrals', list);
    return new Response(JSON.stringify({ state, referrals: list }), { headers: { 'content-type': 'application/json' } });
  }
}

async function afdianOrder(order, env) {
  if (!env.AFDIAN_USER_ID || !env.AFDIAN_TOKEN) return null;
  const params = JSON.stringify({ out_trade_no: order });
  const ts = Math.floor(Date.now() / 1000);
  const signText = `${env.AFDIAN_TOKEN}params${params}ts${ts}user_id${env.AFDIAN_USER_ID}`;
  const response = await fetch('https://afdian.com/api/open/query-order', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ user_id: env.AFDIAN_USER_ID, params, ts, sign: md5(signText) }),
  });
  const answer = await response.json().catch(() => null);
  // null when 爱发电 could not be asked, false when it said no.
  if (!answer || answer.ec !== 200) {
    console.log('afdian', JSON.stringify(answer));
    return null;
  }
  const plans = clean(env.AFDIAN_PLANS).split(',').map(clean).filter(Boolean);
  // The two-person pack's plans: each order gives two codes.
  const duos = clean(env.AFDIAN_DUO_PLANS).split(',').map(clean).filter(Boolean);
  const isIn = (o, list) => list.includes(o.plan_id) || (o.sku_detail || []).some((s) => list.includes(s.plan_id));
  const found = (answer.data?.list || []).find((o) => String(o.out_trade_no).toLowerCase() === order && Number(o.status) === 2 && (!plans.length || isIn(o, plans) || isIn(o, duos)));
  if (!found) return false;
  const when = Number(found.create_time) ? new Date(Number(found.create_time) * 1000) : new Date();
  return {
    name: `爱发电 #${order.replace(/[^0-9a-z]/g, '').slice(-6)}`,
    date: when.toISOString().slice(0, 10),
    who: found.user_id ? await sha256(`afdian:${found.user_id}`) : '',
    amount: Number(found.total_amount) || 0,
    currency: 'CNY',
    seats: duos.length && isIn(found, duos) ? 2 : 1,
  };
}

async function sign(env, fields) {
  return signWith448(env, fields, 'lumtub-license-v2\n', 'LT2.');
}

const licenseDer = (env) => Uint8Array.from(atob(env.LICENSE_KEY.replace(/\s/g, '')), (c) => c.charCodeAt(0));
const b64url = (bytes) => btoa(String.fromCharCode(...new Uint8Array(bytes))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');

// Ed25519, for receipts older versions read.
async function signWith(env, fields, contextText, prefix) {
  const key = await crypto.subtle.importKey('pkcs8', licenseDer(env), { name: 'Ed25519' }, false, ['sign']);
  const payload = new TextEncoder().encode(JSON.stringify(fields));
  const signature = await crypto.subtle.sign({ name: 'Ed25519' }, key, withContext(contextText, payload));
  return `${prefix}${b64url(payload)}.${b64url(signature)}`;
}

// The Ed448 secret key: HKDF-SHA-512 of the Ed25519 seed (the last 32
// bytes of LICENSE_KEY's DER). The learning packs workflow derives the same
// one with openssl to sign the dictionary sums.
async function ed448Key(env) {
  const seed = await crypto.subtle.importKey('raw', licenseDer(env).slice(-32), 'HKDF', false, ['deriveBits']);
  const info = new TextEncoder().encode('lumtub license ed448 v1');
  return new Uint8Array(await crypto.subtle.deriveBits({ name: 'HKDF', hash: 'SHA-512', salt: new Uint8Array(0), info }, seed, 57 * 8));
}

async function signWith448(env, fields, contextText, prefix) {
  const payload = new TextEncoder().encode(JSON.stringify(fields));
  const signature = ed448.sign(withContext(contextText, payload), await ed448Key(env));
  return `${prefix}${b64url(payload)}.${b64url(signature)}`;
}

// MD5, which 爱发电's API signs with and Web Crypto lacks (RFC 1321).
function md5(text) {
  const bytes = new TextEncoder().encode(text);
  const words = new Uint32Array(((bytes.length + 8 >> 6) + 1) * 16);
  for (let i = 0; i < bytes.length; i++) words[i >> 2] |= bytes[i] << (i % 4 * 8);
  words[bytes.length >> 2] |= 0x80 << (bytes.length % 4 * 8);
  words[words.length - 2] = bytes.length * 8;
  const s = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
  const k = Array.from({ length: 64 }, (_, i) => Math.floor(Math.abs(Math.sin(i + 1)) * 2 ** 32) >>> 0);
  let [a0, b0, c0, d0] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
  for (let chunk = 0; chunk < words.length; chunk += 16) {
    let [a, b, c, d] = [a0, b0, c0, d0];
    for (let i = 0; i < 64; i++) {
      let f;
      let g;
      if (i < 16) { f = (b & c) | (~b & d); g = i; }
      else if (i < 32) { f = (d & b) | (~d & c); g = (5 * i + 1) % 16; }
      else if (i < 48) { f = b ^ c ^ d; g = (3 * i + 5) % 16; }
      else { f = c ^ (b | ~d); g = (7 * i) % 16; }
      const t = d;
      d = c;
      c = b;
      const sum = (a + f + k[i] + words[chunk + g]) >>> 0;
      b = (b + ((sum << s[(i >> 4) * 4 + i % 4]) | (sum >>> (32 - s[(i >> 4) * 4 + i % 4])))) >>> 0;
      a = t;
    }
    a0 = (a0 + a) >>> 0; b0 = (b0 + b) >>> 0; c0 = (c0 + c) >>> 0; d0 = (d0 + d) >>> 0;
  }
  return [a0, b0, c0, d0].map((v) => [0, 8, 16, 24].map((sh) => ((v >>> sh) & 255).toString(16).padStart(2, '0')).join('')).join('');
}

export { md5, sign };

// Read aloud ------------------------------------------------------------

const AZURE_VOICES = {
  en: 'en-US-JennyNeural', zh: 'zh-CN-XiaoxiaoNeural', ja: 'ja-JP-NanamiNeural', ko: 'ko-KR-SunHiNeural', es: 'es-ES-ElviraNeural',
  fr: 'fr-FR-DeniseNeural', de: 'de-DE-KatjaNeural', it: 'it-IT-ElsaNeural', ru: 'ru-RU-SvetlanaNeural', pl: 'pl-PL-ZofiaNeural',
  pt: 'pt-BR-FranciscaNeural', 'pt-BR': 'pt-BR-FranciscaNeural', 'pt-PT': 'pt-PT-RaquelNeural',
  'es-ES': 'es-ES-ElviraNeural', 'es-MX': 'es-MX-DaliaNeural',
};
// New words made a day: per device, and in all (about 500 a day stays
// within Azure's 500,000 free characters a month).
const SPEAK_PER_DEVICE = 80;
const SPEAK_PER_DAY = 500;
const SPEAK_MAX_CHARS = 40;

async function speak(request, env) {
  const ask = await request.json().catch(() => ({}));
  const language = clean(ask.language);
  // eslint-disable-next-line no-control-regex -- control characters are what it removes.
  const text = String(ask.text || '').replace(/[\u0000-\u001f]/g, '').trim();
  const device = clean(ask.device);
  const voice = AZURE_VOICES[language];
  if (!voice || !text || [...text].length > SPEAK_MAX_CHARS || !/^[0-9a-f]{16,64}$/.test(device)) return reply({ error: 'ask' }, 400);
  const azure = env.AZURE_TTS_KEY && /^[a-z0-9]+$/.test(clean(env.AZURE_TTS_REGION));
  if (!azure && !env.GOOGLE_TTS_KEY) return reply({ error: 'off' }, 503);
  const cache = caches.default;
  const key = new Request(`https://speak.lumtub/${language}/${await sha256(`${voice}\n${text}`)}.mp3`);
  const kept = await cache.match(key);
  if (kept) return withCors(kept);

  const day = new Date().toISOString().slice(0, 10);
  const mine = `speak:${day}:${device}`;
  const all = `speak:${day}`;
  const [used, total] = await Promise.all([env.LICENSES.get(mine), env.LICENSES.get(all)]);
  if ((Number(used) || 0) >= SPEAK_PER_DEVICE || (Number(total) || 0) >= SPEAK_PER_DAY) return reply({ error: 'busy' }, 429);
  await Promise.all([
    env.LICENSES.put(mine, String((Number(used) || 0) + 1), { expirationTtl: 2 * 86400 }),
    env.LICENSES.put(all, String((Number(total) || 0) + 1), { expirationTtl: 2 * 86400 }),
  ]);

  const made = azure ? await azureVoice(text, voice, env) : await googleVoice(text, language, env);
  if (!made) return reply({ error: 'voice' }, 502);
  const sound = new Response(made, { headers: { 'content-type': 'audio/mpeg', 'cache-control': 'public, max-age=31536000' } });
  await cache.put(key, sound.clone());
  return withCors(sound);
}

async function azureVoice(text, voice, env) {
  const escaped = text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const ssml = `<speak version="1.0" xml:lang="${voice.slice(0, 5)}"><voice name="${voice}">${escaped}</voice></speak>`;
  const answer = await fetch(`https://${clean(env.AZURE_TTS_REGION)}.tts.speech.microsoft.com/cognitiveservices/v1`, {
    method: 'POST',
    headers: {
      'Ocp-Apim-Subscription-Key': env.AZURE_TTS_KEY,
      'Content-Type': 'application/ssml+xml',
      'X-Microsoft-OutputFormat': 'audio-24khz-48kbitrate-mono-mp3',
      'User-Agent': 'Lumtub',
    },
    body: ssml,
  });
  if (!answer.ok) {
    console.log('azure', answer.status);
    return null;
  }
  return await answer.arrayBuffer();
}

const GOOGLE_LANGUAGES = {
  en: 'en-US', zh: 'cmn-CN', ja: 'ja-JP', ko: 'ko-KR', es: 'es-ES', fr: 'fr-FR', de: 'de-DE', it: 'it-IT', ru: 'ru-RU', pl: 'pl-PL',
  pt: 'pt-BR', 'pt-BR': 'pt-BR', 'pt-PT': 'pt-PT', 'es-ES': 'es-ES', 'es-MX': 'es-US',
};

async function googleVoice(text, language, env) {
  const answer = await fetch('https://texttospeech.googleapis.com/v1/text:synthesize', {
    method: 'POST',
    headers: { 'X-Goog-Api-Key': env.GOOGLE_TTS_KEY, 'Content-Type': 'application/json' },
    body: JSON.stringify({ input: { text }, voice: { languageCode: GOOGLE_LANGUAGES[language] }, audioConfig: { audioEncoding: 'MP3' } }),
  });
  const json = answer.ok ? await answer.json().catch(() => null) : null;
  if (typeof json?.audioContent !== 'string') {
    console.log('google', answer.status);
    return null;
  }
  return Uint8Array.from(atob(json.audioContent), (c) => c.charCodeAt(0));
}

function withCors(response) {
  const out = new Response(response.body, response);
  out.headers.set('access-control-allow-origin', '*');
  return out;
}
