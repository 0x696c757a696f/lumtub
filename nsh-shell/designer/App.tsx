import './src/fonts';
import {mount, openUrl, Scroll, signal, Text, View, windowSize} from 'nsh';
import {Button} from 'nsh/base';
import {address, dropFiles, pickFiles, pickFolder, save} from './src/files';
import {Panel} from './src/panel';
import {Window} from './src/preview';
import {Tv} from './src/tv';
import {
  type Device,
  DEVICES,
  dark,
  device,
  facts,
  openBuiltIn,
  page,
  problem,
  setDark,
  setDevice,
} from './src/state';
import {Action, Segments} from './src/ui';

const GUIDE =
  'https://github.com/0x696c757a696f/lumtub/blob/main/skins/README.md';

/** From this width on the panel stands beside the preview. */
const WIDE = 960;

async function start(): Promise<void> {
  const asked = await address();
  const kind = DEVICES.find(d => d.id === asked.get('device'));
  if (kind) setDevice(kind.id);
  else if (windowSize().width < 600) setDevice('mobile');
  if (asked.get('page') === 'watch') page.set('watch');
  await openBuiltIn(asked.get('skin') ?? 'mint');
  if (asked.get('side') === 'dark') setDark(true);
}
void start();

function TopBar(props: {compact: boolean}) {
  return (
    <View class="h-14 flex-row items-center gap-2 border-b border-border px-4">
      <Text class="text-base font-semibold text-foreground">Lumtub</Text>
      <Text class="text-base text-muted-foreground">Skin designer</Text>
      <View class="flex-1" />
      <If when={!props.compact}>
        <Button
          role="link"
          accessibilityLabel="How skins are written"
          onPress={() => void openUrl(GUIDE)}
          class="h-11 justify-center rounded-md px-3 hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
        >
          <Text class="text-sm font-medium text-primary">How skins are written</Text>
        </Button>
      </If>
      <Action
        label="Open skin folder"
        icon="folderOpen"
        compact={props.compact}
        onPress={() => void pickFolder()}
      />
      <Action
        label="Open files"
        icon="fileArrowUp"
        compact={props.compact}
        onPress={() => void pickFiles()}
      />
      <Action
        label="Save skin.jsonc"
        icon="downloadSimple"
        main
        compact={props.compact}
        disabled={problem() !== ''}
        onPress={save}
      />
    </View>
  );
}

function ViewBar() {
  return (
    <View class="flex-row flex-wrap items-center justify-center gap-2 px-4 py-2">
      <Segments
        label="Device"
        items={DEVICES}
        value={device()}
        onChange={(id: Device) => setDevice(id)}
      />
      <Segments
        label="Page"
        items={[
          {id: 'home', label: 'Home'},
          {id: 'watch', label: 'Watch'},
        ]}
        value={page()}
        onChange={id => page.set(id)}
      />
      <Segments
        label="Side"
        items={[
          {id: 'light', label: 'Light'},
          {id: 'dark', label: 'Dark'},
        ]}
        value={dark() ? 'dark' : 'light'}
        disabled={facts()?.sides !== 'both'}
        onChange={id => setDark(id === 'dark')}
      />
    </View>
  );
}

function Preview() {
  const size = () => DEVICES.find(d => d.id === device()) ?? DEVICES[0];
  const room = signal({width: 0, height: 0});
  const scale = () =>
    room().width > 0
      ? Math.min(room().width / size().width, room().height / size().height, 1)
      : 1;
  const sides = () => facts()?.sides ?? 'light';
  return (
    <View class="flex-1">
      <View
        class="flex-1 items-center justify-center"
        onLayout={e =>
          room.set({
            width: e.bounds.size.width - 32,
            height: e.bounds.size.height - 16,
          })
        }
      >
        <If when={facts()}>
          <View
            accessibilityLabel={`Preview of ${facts()?.name ?? 'the skin'}`}
            style={{width: size().width * scale(), height: size().height * scale()}}
          >
            <View
              style={{
                width: size().width,
                height: size().height,
                scale: scale(),
                transformOrigin: 'top left',
                overflow: 'hidden',
                borderRadius: device() === 'mobile' ? 28 : 8,
                boxShadow: '0 12px 32px #00000042',
              }}
            >
              <If
                when={device() === 'tv'}
                else={<Window width={size().width} height={size().height} />}
              >
                <Tv width={size().width} height={size().height} />
              </If>
            </View>
          </View>
        </If>
      </View>
      <Text class="px-4 pb-3 text-center text-xs text-muted-foreground">
        {`${size().label} · ${size().width} × ${size().height} · ${
          sides() === 'both'
            ? 'This skin has a light and a dark side.'
            : `This skin has one look ("brightness": "${sides()}").`
        }`}
      </Text>
    </View>
  );
}

function App() {
  const wide = () => windowSize().width >= WIDE;
  return (
    <View
      class="bg-background"
      style={{width: windowSize().width, height: windowSize().height}}
      onFileDrop={e => void dropFiles(e.files)}
    >
      <TopBar compact={!wide()} />
      <If
        when={wide()}
        else={
          <Scroll class="flex-1">
            <ViewBar />
            <View class="h-[440px]">
              <Preview />
            </View>
            <View class="h-[900px] border-t border-border">
              <Panel />
            </View>
          </Scroll>
        }
      >
        <View class="flex-1 flex-row">
          <View class="w-[400px] border-r border-border">
            <Panel />
          </View>
          <View class="flex-1">
            <ViewBar />
            <Preview />
          </View>
        </View>
      </If>
    </View>
  );
}

mount(App);
