import {Image, mount, signal, Text, View} from 'nsh';
import {Skins} from 'lumtub-designer';

const facts = signal('loading');
const fill = signal('');
const tokens = signal<Record<string, string>>({});

async function start() {
  const text = await (await fetch('skins/aero/skin.jsonc')).text();
  try {
    const opened = Skins.open(text);
    const theme = JSON.parse(Skins.theme());
    tokens.set(theme.cssVars.light);
    const svg = Skins.surface('window', false, 800, 500);
    fill.set(svg ? `data:image/svg+xml;utf8,${encodeURIComponent(svg)}` : '');
    facts.set(`${opened.name} (${opened.id}), ${opened.sides}, missing ${opened.missing.join(' ')}`);
  } catch (e) {
    facts.set(String(e));
  }
}
start();

function App() {
  return (
    <View style={{padding: 24, gap: 12}}>
      <Text>{facts()}</Text>
      <View style={{width: 800, height: 500, backgroundColor: tokens().background}}>
        <Image src={fill()} style={{position: 'absolute', left: 0, top: 0, width: '100%', height: '100%'}} />
        <Text style={{color: tokens().foreground, padding: 20}}>Page text on the skin</Text>
      </View>
    </View>
  );
}

mount(App);
