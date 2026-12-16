import {cleanup, platform, signal, Text, View} from 'nsh';
import {Cast, type CastDevice} from 'lumtub-native';
import {
  castSession,
  castTo,
  type CastVideo,
  pinAsked,
  stopCasting,
} from '../app/cast';
import {clock} from '../app/clock';
import {tr, trMessage} from '../app/l10n';
import {
  CAST_HEIGHTS,
  castFormats,
  castMaxHeight,
  useCastFormat,
  useCastMaxHeight,
} from '../app/preferences';
import {
  Button,
  Choice,
  Icon,
  Modal,
  Prompt,
  SeekBar,
  Spinner,
  space,
  type,
} from '../ui';
import {SettingRow} from './settings';

/** How often what a search found is taken, in milliseconds. */
const TAKE_EVERY = 500;

/** The formats a device can be cast in, `auto` for the app's choice. */
const FORMATS: Record<string, string> = {
  auto: 'Auto',
  ts: 'MPEG-TS',
  hls: 'HLS',
  mp4: 'MP4',
  mkv: 'MKV',
};
const PROTOCOLS: Record<string, string> = {
  chromecast: 'Chromecast',
  dlna: 'DLNA',
  airplay: 'AirPlay',
};
const ICONS = {
  chromecast: 'screencast',
  airplay: 'airplay',
  dlna: 'television',
} as const;

/** The video the cast dialog is open for. */
const asked = signal<CastVideo | null>(null);

/** Opens the list of TVs and Chromecasts to cast [video] to. */
export function askCast(video: CastVideo): void {
  asked.set(video);
}

/** The cast dialog, while asked for; the app holds one. */
export function CastDialogHost() {
  return (
    <>
      <If when={asked()}>
        {video => (
          <CastDialog video={video()} onClose={() => asked.set(null)} />
        )}
      </If>
      <If when={pinAsked()}>
        {pin => (
          <Prompt
            title={tr('Pair with {0}', pin().name)}
            label={tr('Enter the PIN shown on the TV.')}
            confirm={tr('Pair')}
            onDone={text => {
              if (text != null && !text.trim()) return;
              pinAsked.set(null);
              pin().answer(text?.trim());
            }}
          />
        )}
      </If>
    </>
  );
}

/** The format [id] is cast in, as the choice lists it. */
const formatOf = (id: string) => castFormats()[id] || 'auto';

/** Lists the TVs and Chromecasts on the network and casts the playing
 * video to the one picked (`_CastDialog`). */
function CastDialog(props: {video: CastVideo; onClose: () => void}) {
  const devices = signal<CastDevice[]>([]);
  const searching = signal(false);
  let search = 0;
  let timer: ReturnType<typeof setInterval> | undefined;

  function stopSearch() {
    if (timer) clearInterval(timer);
    timer = undefined;
    if (searching()) Cast.cancel(search);
    searching.set(false);
  }
  function startSearch() {
    stopSearch();
    devices.set([]);
    searching.set(true);
    search = Cast.search();
    timer = setInterval(() => {
      const found = Cast.found(search);
      if (found.devices.length > 0)
        devices.set([...devices(), ...found.devices]);
      if (!found.searching) {
        searching.set(false);
        stopSearch();
      }
    }, TAKE_EVERY);
  }
  startSearch();
  cleanup(stopSearch);

  const quality = () => {
    const height = castMaxHeight();
    if (height > 1080)
      return tr(
        'Above 1080p the picture is VP9 or AV1 at up to 60 fps, which needs a newer TV or Chromecast',
      );
    return height < 1080
      ? tr('720p H.264, for a slow network or an older TV')
      : tr('1080p H.264, which nearly every TV plays');
  };
  const heights = () => [
    {value: '720', title: '720p'},
    {value: '1080', title: tr('Auto (1080p)')},
    {value: '1440', title: '2K (1440p)'},
    {value: '2160', title: '4K (2160p)'},
    {value: '4320', title: '8K (4320p)'},
  ];

  return (
    <Modal
      open
      width={460}
      title={tr('Cast')}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Refresh')}
            variant="ghost"
            disabled={searching()}
            onPress={startSearch}
          />
          <Button label={tr('Close')} variant="ghost" onPress={props.onClose} />
        </>
      }
    >
      <View style={{gap: space.sm, flexShrink: 1}}>
        <If when={castSession().active}>
          <SettingRow
            icon="airplay"
            title={tr('Casting to {0}', castSession().device)}
          >
            <Button
              label={tr('Stop casting')}
              variant="ghost"
              onPress={() => (
                props.onClose(),
                void stopCasting(props.video.seek)
              )}
            />
          </SettingRow>
        </If>
        <SettingRow
          icon="television"
          title={tr('Cast quality')}
          subtitle={quality()}
        >
          <Choice
            label={tr('Cast quality')}
            items={heights()}
            value={String(castMaxHeight())}
            onChange={v =>
              CAST_HEIGHTS.includes(Number(v) as 720) &&
              useCastMaxHeight(Number(v))
            }
          />
        </SettingRow>
        <If when={searching()}>
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.md,
              paddingVertical: space.sm,
            }}
          >
            <Spinner size={20} />
            <Text class="text-muted-foreground" style={{fontSize: type.body}}>
              {tr('Searching for devices…')}
            </Text>
          </View>
        </If>
        <If when={!searching() && devices().length === 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, paddingVertical: space.sm}}
          >
            {platform.os === 'windows'
              ? tr(
                  'No devices found. Make sure the TV and this computer are on the same network, casting (DLNA or Chromecast) is turned on, and this app is allowed through the Windows firewall.',
                )
              : tr(
                  'No devices found. Make sure the TV and this computer are on the same network, casting (DLNA or Chromecast) is on on the TV, and Lumtub may use the local network.',
                )}
          </Text>
        </If>
        <Each of={devices()} key={(d: CastDevice) => d.id}>
          {device => (
            <View style={{flexDirection: 'row', alignItems: 'center'}}>
              <View style={{flex: 1}}>
                <SettingRow
                  icon={ICONS[device().protocol as keyof typeof ICONS]}
                  title={device().name}
                  subtitle={[
                    PROTOCOLS[device().protocol],
                    formatOf(device().id) === 'auto'
                      ? ''
                      : FORMATS[formatOf(device().id)],
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                  onPress={() => (
                    props.onClose(),
                    void castTo(device(), props.video)
                  )}
                />
              </View>
              <Choice
                label={tr('Cast format')}
                items={Object.entries(FORMATS).map(([value, title]) => ({
                  value,
                  title: value === 'auto' ? tr(title) : title,
                }))}
                value={formatOf(device().id)}
                onChange={format =>
                  useCastFormat(device().id, format === 'auto' ? '' : format)
                }
              />
            </View>
          )}
        </Each>
      </View>
    </Modal>
  );
}

/** The bar shown under the player while casting: the device, play or
 * pause, a seek slider and 停止投屏; [seek] moves the local player where
 * the device stopped. Empty when nothing is cast. */
export function CastBar(props: {seek: (seconds: number) => void}) {
  const playing = () => castSession().state === 'playing';
  return (
    <If when={castSession().active}>
      <View
        class="bg-secondary rounded-(--radius-lg)"
        style={{
          marginTop: space.md,
          paddingLeft: space.md,
          paddingRight: space.xs,
          paddingVertical: space.sm,
          gap: space.xs,
        }}
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Icon name="airplay" size={20} tone="foreground" />
          <Text
            class="text-secondary-foreground"
            style={{
              flex: 1,
              fontSize: type.body,
              fontWeight: '600',
              numberOfLines: 1,
            }}
          >
            {tr('Casting to {0}', castSession().device)}
          </Text>
          <Button
            label={playing() ? tr('Pause') : tr('Play')}
            icon={playing() ? 'pauseFill' : 'playFill'}
            iconOnly
            variant="ghost"
            onPress={() => void Cast.toggle()}
          />
          <Button
            label={tr('Stop casting')}
            icon="screencast"
            variant="ghost"
            size="sm"
            onPress={() => void stopCasting(props.seek)}
          />
        </View>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Text
            class="text-secondary-foreground font-mono"
            style={{fontSize: type.caption}}
          >
            {clock(castSession().position)}
          </Text>
          <SeekBar
            position={castSession().position}
            length={castSession().duration}
            onSeek={s => void Cast.seek(s)}
          />
          <Text
            class="text-secondary-foreground font-mono"
            style={{fontSize: type.caption}}
          >
            {clock(castSession().duration)}
          </Text>
        </View>
        <If when={castSession().error}>
          {error => (
            <Text
              role="alert"
              class="text-destructive"
              style={{fontSize: type.caption}}
            >
              {tr('Cannot cast: {0}', trMessage(error()))}
            </Text>
          )}
        </If>
      </View>
    </If>
  );
}
