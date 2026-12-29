import './src/fonts';
import {mount, signal, Text, View, windowSize} from 'nsh';
import {Window} from './src/preview';
import {
  DEVICES,
  dark,
  device,
  facts,
  openBuiltIn,
  page,
  problem,
  setDevice,
} from './src/state';

const query = new URLSearchParams(
  (globalThis as {location?: {search?: string}}).location?.search ?? '',
);
if (query.get('device')) setDevice(query.get('device') as never);
if (query.get('page') === 'watch') page.set('watch');
void openBuiltIn(query.get('skin') ?? 'mint').then(() => {
  if (query.get('dark') === '1') dark.set(true);
});

function App() {
  const size = () => DEVICES.find(d => d.id === device()) ?? DEVICES[0];
  const room = signal({width: 0, height: 0});
  const scale = () =>
    room().width > 0
      ? Math.min(room().width / size().width, room().height / size().height, 1)
      : 1;
  return (
    <View class="flex-1 bg-background" style={{width: windowSize().width, height: windowSize().height}}>
      <Text class="text-foreground p-2">{`${facts()?.name ?? ''} ${problem()}`}</Text>
      <View
        class="flex-1 items-center justify-center"
        onLayout={e =>
          room.set({width: e.bounds.size.width - 48, height: e.bounds.size.height - 48})
        }
      >
        <If when={facts()}>
          <View
            style={{
              width: size().width * scale(),
              height: size().height * scale(),
            }}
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
              <Window width={size().width} height={size().height} />
            </View>
          </View>
        </If>
      </View>
    </View>
  );
}

mount(App);
