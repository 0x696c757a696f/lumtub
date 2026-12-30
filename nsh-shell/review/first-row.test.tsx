import {open, test} from 'nsh/test';

const channels = Array.from({length: 30}, (_, c) => ({
  id: `UC${String(c).padStart(22, '0')}`,
  name: `Channel ${c}`,
}));
const kept = Array.from({length: 60}, (_, i) => {
  const n = 180 - i;
  const c = n % 30;
  return {
    id: `vid${n}`.padEnd(11, 'x'),
    kind: 'video', members: false, playlist: '', title: `V${n} channel ${c}`,
    channel: `Channel ${c}`,
    channelId: channels[c].id,
    seconds: 100 + n,
    views: n,
    live: false,
    length: '1:40',
    count: `${n} views`,
    thumbnail: '',
    published: 1798600000 + n * 60,
  };
});

for (const skin of ['', 'messenger'])
  test(`the first row ${skin}`, async () => {
    const app = await open('../App.tsx', {
      width: 1500,
      height: 820,
      storage: {
        skin,
        follows: JSON.stringify(channels),
        subscriptionFeed: JSON.stringify(kept),
      },
    });
    let n = 0;
    const shot = async (what: string) => {
      const texts = app.texts().filter(t => /^V\d+ channel/.test(t));
      await app.screenshot(
        `shots/blank-${skin || 'mint'}-${String(n++).padStart(2, '0')}-${what}.png`,
      );
      console.log('SHOT', n - 1, what, texts.slice(0, 12).join(','));
    };
    await app.press('role:tab[Subscriptions]');
    await app.wait(700);
    await shot('kept');
    await app.wait(1200);
    await shot('read');
    await app.wait(3000);
    await shot('lives');
    for (const c of [7, 3, 9]) {
      await app.press(`text:Channel ${c} >> nth=0`);
      await app.wait(60 * c);
      await shot(`pick${c}`);
      await app.wait(900);
      await shot(`picked${c}`);
      await app.press('role:button[Show all]');
      await app.wait(1200);
      await shot(`all${c}`);
    }
    for (let i = 0; i < 3; i++) {
      await app.press('role:button[Refresh]');
      await app.wait(1450 + i * 150);
      await shot(`again${i}`);
      await app.wait(3500);
      await shot(`again${i}later`);
    }
  }, 180000);
