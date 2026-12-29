// Runs Google's BotGuard in a blank page for a PO token (crates/lumtub-extractor/src/pot.rs).
// The page has no network of its own: lumtub_core fetches the challenge and
// trades the answer for an integrity token (crates/lumtub-extractor/src/pot.rs).
// The steps follow BgUtils (LuanRT/BgUtils, MIT) and yt-dlp's PO Token Guide.
//
// lumtubPot.answer(challenge) runs the challenge's interpreter and program
// and resolves to BotGuard's answer; lumtubPot.mint(integrityToken, id)
// resolves to the PO token for id (URL-safe base64). Each step gives up
// after a few seconds rather than hang the caller.
(() => {
  if (globalThis.lumtubPot) return;

  const fromBase64 = (text) => {
    const plain = text.replace(/-/g, '+').replace(/_/g, '/').replace(/\./g, '=');
    const binary = atob(plain);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes;
  };

  const toUrlBase64 = (bytes) => {
    let binary = '';
    for (const b of bytes) binary += String.fromCharCode(b);
    return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_');
  };

  const within = (ms, what, promise) =>
    Promise.race([
      promise,
      new Promise((_, reject) => {
        setTimeout(() => reject(new Error(`${what} took over ${ms} ms`)), ms);
      }),
    ]);

  let signals = null;

  globalThis.lumtubPot = {
    async answer(challenge) {
      // The interpreter defines globalThis[globalName], BotGuard's VM. It
      // is Google's script, which is the point of this page.
      // eslint-disable-next-line no-new-func
      new Function(challenge.script)();
      const vm = globalThis[challenge.globalName];
      if (!vm || typeof vm.a !== 'function') throw new Error('BotGuard did not load');
      let snapshot = null;
      const loaded = new Promise((resolve) => {
        const functionsReady = (asyncSnapshot) => {
          snapshot = asyncSnapshot;
          resolve();
        };
        vm.a(challenge.program, functionsReady, true, undefined, () => {}, [[], []]);
      });
      await within(10000, 'Loading BotGuard', loaded);
      const output = [];
      const response = await within(
        10000,
        'BotGuard',
        new Promise((resolve) => {
          snapshot(resolve, [undefined, undefined, output, undefined]);
        }),
      );
      if (typeof response !== 'string' || !response) throw new Error('BotGuard gave no answer');
      signals = output;
      return response;
    },

    async mint(integrityToken, identifier) {
      const getMinter = signals && signals[0];
      if (typeof getMinter !== 'function') throw new Error('BotGuard has no minter');
      const minter = await within(5000, 'Making the minter', getMinter(fromBase64(integrityToken)));
      if (typeof minter !== 'function') throw new Error('BotGuard gave no minter');
      const token = await within(5000, 'Minting', minter(new TextEncoder().encode(identifier)));
      if (!(token instanceof Uint8Array) || token.length < 16) throw new Error('BotGuard minted nothing');
      return toUrlBase64(token);
    },
  };
})();
