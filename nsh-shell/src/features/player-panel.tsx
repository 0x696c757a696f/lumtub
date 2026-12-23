import {cleanup, type JSX, keymap, Scroll, signal, Text, View} from 'nsh';
import {type AudioLanguage, Languages} from 'lumtub-native';
import {language, tr} from '../app/l10n';
import {watchesLikePhone} from '../app/form';
import {say} from '../app/say';
import {
  AUDIO_QUALITIES,
  audioQuality,
  CODECS,
  DANMAKU_AREAS,
  danmaku,
  type DanmakuLook,
  formatStatus,
  PLAY_ORDERS,
  type PlayOrder,
  playOrder,
  sponsorBlock,
  STRATEGIES,
  strategy,
  useDanmaku,
  useFormats,
  usePlayOrder,
  useSwitch,
} from '../app/preferences';
import {
  Button,
  Chips,
  Choice,
  Icon,
  type IconName,
  OnOff,
  Pressable,
  space,
  type,
  ValueSlider,
} from '../ui';

/** How the picture fills its box (lib/ui/player_controls.dart `VideoFit`),
 * by the names the player's `fit` command reads. */
export const FITS = [
  {value: 'contain', label: 'Auto'},
  {value: 'fill', label: 'Stretch'},
  {value: 'cover', label: 'Crop'},
  {value: 'fitWidth', label: 'Monospace'},
  {value: 'fitHeight', label: 'Equal height'},
  {value: 'none', label: 'Original'},
  {value: '4:3', label: '4:3'},
  {value: '16:9', label: '16:9'},
];
/** Turns and zoom levels of the picture (lib/picture_transform.dart). */
export const ROTATIONS = [0, 90, 180, 270];
export const ZOOMS = [1, 1.25, 1.5, 2];
/** The sleep timer's choices: off, after this video, or minutes. */
export const SLEEP_OFF = -1;
export const SLEEP_AFTER = 0;
const SLEEP_MINUTES = [15, 30, 45, 60, 90];
/** The panel's width, in points. */
const PANEL_WIDTH = 360;
/** The bullet chat panel's. */
const DANMAKU_WIDTH = 380;

/** An audio track of the video playing, as the player's `tracks` event
 * lists them. */
export interface AudioTrack {
  id: number;
  title: string;
  language: string;
  selected: boolean;
}

/** What the More settings panel shows and changes; the watch page holds
 * it for the video playing. */
export interface PanelState {
  pinned: boolean;
  audioOnly: boolean;
  mirrored: boolean;
  /** The A-B loop's points, in seconds. */
  loopA: number | null;
  loopB: number | null;
  fit: string;
  rotation: number;
  zoom: number;
  audioTracks: AudioTrack[];
  /** Minutes left of the sleep timer, [SLEEP_AFTER] to pause after this
   * video, [SLEEP_OFF] for none. */
  sleep: number;
  /** The text of the subtitle shown now. */
  subtitleText: string;
  /** The playback statistics show over the picture. */
  stats: boolean;
}

/** What the panel's entries do. */
export interface PanelActions {
  togglePinned: () => void;
  toggleAudioOnly: () => void;
  toggleMirror: () => void;
  toggleStats: () => void;
  markLoop: () => void;
  enterMini: () => void;
  setFit: (fit: string) => void;
  setRotation: (degrees: number) => void;
  setZoom: (factor: number) => void;
  openPictureSettings: () => void;
  setAudioTrack: (id: number) => void;
  /** A sound language of `Playable.audioLanguages`, '' for the original. */
  setAudioLanguage: (code: string) => void;
  setSleep: (choice: number) => void;
  openSubtitleSettings: () => void;
  screenshot: () => void;
  openSubtitleList: () => void;
  copySubtitle: () => void;
  reload: () => void;
  openShortcuts: () => void;
  close: () => void;
}

export const playOrderNames = (): Record<PlayOrder, string> => ({
  pause: tr('Pause when finished'),
  listOrder: tr('Play in order'),
  singleCycle: tr('Loop one'),
  listCycle: tr('Loop list'),
  autoPlayRelated: tr('Autoplay next'),
});

/** A track's name in the menu (`trackLabel`): yt-dlp names formats like
 * `251-4 - audio only (English (US) original (default), medium)`; else its
 * title and language, or its number. */
export function trackName(track: AudioTrack): string {
  const match = /^(\d+)(-\w+)? - audio only \((.*)\)$/.exec(track.title);
  if (match) {
    const format = Number(match[1]);
    const codec = [249, 250, 251].includes(format)
      ? 'Opus'
      : [139, 140, 141].includes(format)
        ? 'AAC'
        : '';
    return [
      match[3],
      codec,
      (match[2] ?? '').includes('drc') ? tr('Volume normalization') : '',
    ]
      .filter(p => p)
      .join(' · ');
  }
  return (
    [track.title, track.language].filter(p => p).join(' · ') ||
    tr('Track {0}', track.id)
  );
}

/** The player's More settings (lib/ui/player_controls_panel.dart): quick
 * switches, then Video, Sound, Play and Tools; a reload applies what
 * changes how the video is fetched. */
export function MorePanel(props: {
  state: PanelState;
  actions: PanelActions;
  /** The languages the video's sound comes in. */
  languages: AudioLanguage[];
  onReloadWith: () => void;
}) {
  const s = () => props.state;
  const a = props.actions;
  /** Each language as `audioLanguageLabel` names it: "Spanish (US)
   * (original)". */
  const languageItems = () => {
    const names = Languages.names(
      language(),
      props.languages.map(l => l.base),
    );
    return props.languages.map((l, i) => {
      const name = names[i] || l.base;
      const label = l.region ? `${name} (${l.region})` : name;
      return {
        value: l.code,
        title:
          l.kind === 'original'
            ? tr('{0} (original)', label)
            : l.kind === 'auto'
              ? tr('{0} (automatic dub)', label)
              : l.kind === 'described'
                ? tr('{0} (audio description)', label)
                : label,
      };
    });
  };
  const loopLabel = () =>
    s().loopA !== null && s().loopB !== null
      ? tr('A-B looping')
      : s().loopA !== null
        ? tr('Set point B')
        : tr('A-B loop');
  const codecs = () =>
    formatStatus()
      .disabled.map(id => CODECS.find(c => c.id === id)?.name ?? id)
      .join(', ');
  const sleepLabel = () =>
    s().sleep > 0
      ? tr('Sleep timer (pauses in {0} min)', s().sleep)
      : tr('Sleep timer');
  const sleepValue = () => (s().sleep > 0 ? 'minutes' : String(s().sleep));
  return (
    <PlayerPanel title={tr('More settings')} onClose={a.close}>
      <Scroll style={{flex: 1}}>
        <View
          style={{
            paddingHorizontal: space.md,
            paddingBottom: space.lg,
            gap: space.xs,
          }}
        >
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              gap: space.sm,
              paddingVertical: space.xs,
            }}
          >
            <Toggle
              label={tr('Keep window on top')}
              icon="pushPin"
              on={s().pinned}
              onPress={a.togglePinned}
            />
            <Toggle
              label={tr('Listen only')}
              icon="headphones"
              on={s().audioOnly}
              onPress={a.toggleAudioOnly}
            />
            <Toggle
              label={tr('SponsorBlock')}
              icon="shield"
              on={sponsorBlock()}
              onPress={() => {
                const on = !sponsorBlock();
                useSwitch(sponsorBlock, on);
                say(
                  on
                    ? tr('SponsorBlock turned on')
                    : tr('SponsorBlock turned off'),
                );
              }}
            />
            <Toggle
              label={tr('Playback info')}
              icon="info"
              on={s().stats}
              onPress={a.toggleStats}
            />
            <Toggle
              label={tr('Mirror')}
              icon="flipHorizontal"
              on={s().mirrored}
              onPress={a.toggleMirror}
            />
            <Toggle
              label={loopLabel()}
              icon="repeatOnce"
              on={s().loopA !== null}
              onPress={a.markLoop}
            />
            <Toggle
              label={tr('In-app mini player')}
              icon="pictureInpicture"
              on={false}
              onPress={a.enterMini}
            />
          </View>
          <Heading text={tr('Video')} />
          <Row icon="arrowsOut" label={tr('Aspect ratio')}>
            <Choice
              label={tr('Aspect ratio')}
              items={FITS.map(f => ({value: f.value, title: tr(f.label)}))}
              value={s().fit}
              onChange={a.setFit}
            />
          </Row>
          <Row icon="arrowClockwise" label={tr('Rotate')}>
            <Choice
              label={tr('Rotate')}
              items={ROTATIONS.map(r => ({value: String(r), title: `${r}°`}))}
              value={String(s().rotation)}
              onChange={v => a.setRotation(Number(v))}
            />
          </Row>
          <Row icon="magnifyingGlassPlus" label={tr('Zoom')}>
            <Choice
              label={tr('Zoom')}
              items={ZOOMS.map(z => ({
                value: String(z),
                title: z === 1 ? tr('Original size') : `${z}x`,
              }))}
              value={String(s().zoom)}
              onChange={v => a.setZoom(Number(v))}
            />
          </Row>
          <Link
            icon="slidersHorizontal"
            label={tr('Video and A/V sync adjustments')}
            onPress={a.openPictureSettings}
          />
          <Heading text={tr('Sound')} />
          <Row icon="musicNote" label={tr('Audio quality')}>
            <Choice
              label={tr('Audio quality')}
              items={AUDIO_QUALITIES.map(q => ({
                value: q.id,
                title: tr(q.name),
              }))}
              value={audioQuality()}
              onChange={v => (useFormats({audio: v}), props.onReloadWith())}
            />
          </Row>
          <If when={props.languages.length > 1}>
            <Row icon="musicNotes" label={tr('Audio track')}>
              <Choice
                label={tr('Audio track')}
                items={languageItems()}
                value={props.languages.find(l => l.selected)?.code ?? ''}
                onChange={code => {
                  const chosen = props.languages.find(l => l.code === code);
                  if (chosen)
                    a.setAudioLanguage(
                      chosen.kind === 'original' ? '' : chosen.code,
                    );
                }}
              />
            </Row>
          </If>
          <If when={props.languages.length <= 1 && s().audioTracks.length > 1}>
            <Row icon="musicNotes" label={tr('Audio track')}>
              <Choice
                label={tr('Audio track')}
                items={s().audioTracks.map(t => ({
                  value: String(t.id),
                  title: trackName(t),
                }))}
                value={String(s().audioTracks.find(t => t.selected)?.id ?? '')}
                onChange={v => a.setAudioTrack(Number(v))}
              />
            </Row>
          </If>
          <Heading text={tr('Play')} />
          <Row icon="repeat" label={tr('Playback order')}>
            <Choice
              label={tr('Playback order')}
              items={PLAY_ORDERS.map(o => ({
                value: o,
                title: playOrderNames()[o],
              }))}
              value={playOrder()}
              onChange={v => usePlayOrder(v as PlayOrder)}
            />
          </Row>
          <Row icon="moonStars" label={sleepLabel()}>
            <Choice
              label={tr('Sleep timer')}
              items={[
                {value: String(SLEEP_OFF), title: tr('Off')},
                {
                  value: String(SLEEP_AFTER),
                  title: tr('After the current video'),
                },
                ...SLEEP_MINUTES.map(m => ({
                  value: String(m),
                  title: tr('{0} min', m),
                })),
                ...(s().sleep > 0
                  ? [{value: 'minutes', title: tr('{0} min', s().sleep)}]
                  : []),
              ]}
              value={sleepValue()}
              onChange={v => v !== 'minutes' && a.setSleep(Number(v))}
            />
          </Row>
          <Row icon="filmStrip" label={tr('Playback strategy')}>
            <Choice
              label={tr('Playback strategy')}
              items={STRATEGIES.map(st => ({value: st.id, title: tr(st.name)}))}
              value={strategy()}
              onChange={v => (useFormats({strategy: v}), props.onReloadWith())}
            />
          </Row>
          <Link
            icon="prohibit"
            label={tr('Disabled video codecs')}
            detail={codecs() || tr('None')}
            onPress={a.openPictureSettings}
          />
          <Link
            icon="subtitles"
            label={tr('Subtitles')}
            onPress={a.openSubtitleSettings}
          />
          <Heading text={tr('Tools')} />
          <Link
            icon="camera"
            label={tr('Screenshot (S)')}
            detail={tr('Saved to Pictures\\Lumtub and copied to the clipboard')}
            onPress={a.screenshot}
          />
          <Link
            icon="textAlignLeft"
            label={tr('Subtitle list')}
            detail={tr(
              'Click a line to jump there; A / D previous or next line, R replays',
            )}
            onPress={a.openSubtitleList}
          />
          <If when={s().subtitleText}>
            <Link
              icon="copy"
              label={tr('Copy current subtitle (Ctrl+C)')}
              onPress={a.copySubtitle}
            />
          </If>
          <Link
            icon="arrowsClockwise"
            label={tr('Reload video')}
            detail={tr('Reload from current position')}
            onPress={a.reload}
          />
          <Link
            icon="keyboard"
            label={tr('Keyboard shortcuts')}
            onPress={a.openShortcuts}
          />
        </View>
      </Scroll>
    </PlayerPanel>
  );
}

/** A panel over the player's right side (lib/ui/player_panel.dart
 * `showPlayerPanel`): its title and close button over [children]; Esc
 * closes it too. */
export function PlayerPanel(props: {
  title: string;
  width?: number;
  onClose: () => void;
  children: JSX.Element;
}) {
  cleanup(keymap.bind({escape: props.onClose}));
  return (
    <View
      class={
        watchesLikePhone()
          ? 'bg-popover border-t border-border'
          : 'bg-popover border-l border-border'
      }
      style={{
        position: 'absolute',
        top: 0,
        right: 0,
        bottom: 0,
        width: watchesLikePhone() ? '100%' : (props.width ?? PANEL_WIDTH),
        maxWidth: '100%',
      }}
      onPress={() => undefined}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingLeft: space.lg,
          paddingRight: space.xs,
          paddingVertical: space.xs,
        }}
      >
        <Text
          role="header"
          class="text-popover-foreground"
          style={{fontSize: type.title, fontWeight: '600', flex: 1}}
        >
          {props.title}
        </Text>
        <Button
          label={tr('Close (Esc)')}
          icon="x"
          iconOnly
          variant="ghost"
          onPress={props.onClose}
        />
      </View>
      {props.children}
    </View>
  );
}

/** A quick switch at the panel's top (`PanelToggle`). */
function Toggle(props: {
  label: string;
  icon: IconName;
  on: boolean;
  onPress: () => void;
}) {
  return (
    <Button
      label={props.label}
      icon={props.icon}
      size="sm"
      variant={props.on ? 'primary' : 'secondary'}
      active={props.on}
      onPress={props.onPress}
    />
  );
}

export function Heading(props: {text: string}) {
  return (
    <Text
      role="header"
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        fontWeight: '600',
        paddingTop: space.md,
        paddingHorizontal: space.xs,
      }}
    >
      {props.text}
    </Text>
  );
}

/** A choice of the panel (`PanelChoices`): icon and name, the menu at its
 * end. */
function Row(props: {icon: IconName; label: string; children: JSX.Element}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        minHeight: 40,
        paddingHorizontal: space.xs,
      }}
    >
      <Icon name={props.icon} size={18} tone="muted-foreground" />
      <Text
        class="text-popover-foreground"
        style={{fontSize: type.body, flex: 1}}
      >
        {props.label}
      </Text>
      {props.children}
    </View>
  );
}

/** An action of the panel (`PanelLink`), with what it does under it. */
export function Link(props: {
  icon: IconName;
  label: string;
  detail?: string;
  onPress: () => void;
}) {
  return (
    <Pressable
      look="row"
      accessibilityLabel={props.label}
      onPress={props.onPress}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingHorizontal: space.xs,
        paddingVertical: space.sm,
      }}
    >
      <Icon name={props.icon} size={18} tone="muted-foreground" />
      <View style={{flex: 1, gap: 2}}>
        <Text class="text-popover-foreground" style={{fontSize: type.body}}>
          {props.label}
        </Text>
        <If when={props.detail}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.detail}
          </Text>
        </If>
      </View>
    </Pressable>
  );
}

/** 弹幕 on or off and how they look (lib/ui/danmaku_panel.dart), beside
 * the picture so each change shows while it is made. */
export function DanmakuPanel(props: {onClose: () => void}) {
  /** What a slider shows while it moves; saved when it is let go. */
  const moving = signal<Partial<DanmakuLook>>({});
  const s = () => ({...danmaku(), ...moving()});
  const save = (change: Partial<DanmakuLook>) => (
    moving.set({}),
    useDanmaku(change)
  );
  const slider = (
    label: string,
    value: string,
    key: 'opacity' | 'size' | 'seconds',
    min: number,
    max: number,
    step: number,
  ) => (
    <View style={{paddingHorizontal: space.xs, paddingTop: space.sm}}>
      <View style={{flexDirection: 'row'}}>
        <Text
          class="text-popover-foreground"
          style={{fontSize: type.body, fontWeight: '500', flex: 1}}
        >
          {label}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.body}}>
          {value}
        </Text>
      </View>
      <ValueSlider
        label={label}
        value={s()[key]}
        min={min}
        max={max}
        step={step}
        disabled={!s().enabled}
        onChange={v => moving.set({...moving(), [key]: v})}
        onChangeEnd={v => save({[key]: v})}
      />
    </View>
  );
  const area = () =>
    DANMAKU_AREAS.reduce((a, b) =>
      Math.abs(a.value - s().area) <= Math.abs(b.value - s().area) ? a : b,
    ).value;
  return (
    <PlayerPanel
      title={tr('Bullet chat')}
      width={DANMAKU_WIDTH}
      onClose={props.onClose}
    >
      <Scroll style={{flex: 1}}>
        <View
          style={{
            paddingHorizontal: space.md,
            paddingBottom: space.lg,
            gap: space.xs,
          }}
        >
          <Check
            label={tr('Show bullet chat')}
            detail={tr(
              'Live chat, chat replays and comments that name a moment fly across the picture',
            )}
            on={s().enabled}
            onChange={on => save({enabled: on})}
          />
          {slider(
            tr('Opacity'),
            `${Math.round(s().opacity * 100)}%`,
            'opacity',
            0.2,
            1,
            0.05,
          )}
          {slider(
            tr('Font size'),
            String(Math.round(s().size)),
            'size',
            24,
            96,
            2,
          )}
          {slider(
            tr('Time to cross'),
            tr('{0} s', Math.round(s().seconds)),
            'seconds',
            4,
            20,
            1,
          )}
          <Heading text={tr('Area')} />
          <Chips
            items={[...DANMAKU_AREAS]}
            label={a => tr(a.name)}
            selected={a => a.value === area()}
            disabled={() => !s().enabled}
            onPick={a => save({area: a.value})}
          />
          <Check
            label={tr('Show Super Chats and memberships')}
            on={s().paid}
            disabled={!s().enabled}
            onChange={on => save({paid: on})}
          />
          <Check
            label={tr('Comments that name a moment')}
            detail={tr(
              'On videos without a chat, a comment such as "1:23 the best part" flies at 1:23',
            )}
            on={s().comments}
            disabled={!s().enabled}
            onChange={on => save({comments: on})}
          />
        </View>
      </Scroll>
    </PlayerPanel>
  );
}

/** A switch of the panel, with what it does under it. */
function Check(props: {
  label: string;
  detail?: string;
  on: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingHorizontal: space.xs,
        paddingVertical: space.sm,
        opacity: props.disabled ? 0.38 : 1,
      }}
    >
      <View style={{flex: 1, gap: 2}}>
        <Text class="text-popover-foreground" style={{fontSize: type.body}}>
          {props.label}
        </Text>
        <If when={props.detail}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {props.detail}
          </Text>
        </If>
      </View>
      <OnOff
        label={props.label}
        checked={props.on}
        disabled={props.disabled}
        onChange={props.onChange}
      />
    </View>
  );
}
