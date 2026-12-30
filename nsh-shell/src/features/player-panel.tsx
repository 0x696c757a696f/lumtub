import {effect, Scroll, signal, Text, untracked, View, platform} from 'nsh';
import {type AudioLanguage, Languages, type Quality} from 'lumtub-native';
import {disableCodecs} from '../app/codecs';
import {isPhone, windowFrame} from '../app/form';
import {keyNames, language, tr} from '../app/l10n';
import {
  AUDIO_QUALITIES,
  audioQuality,
  CODECS,
  DANMAKU_AREAS,
  danmaku,
  type DanmakuLook,
  DUBBED_AUDIO,
  danmakuMerge,
  dubbedAudio,
  formatStatus,
  PLAY_ORDERS,
  type PlayOrder,
  playOrder,
  speeds,
  sponsorBlock,
  STRATEGIES,
  strategy,
  useDanmaku,
  useDubbedAudio,
  useFormats,
  usePlayOrder,
  useSwitch,
} from '../app/preferences';
import {say} from '../app/say';
import {
  Button,
  Chips,
  dismiss,
  Modal,
  smoothWheel,
  space,
  type,
  ValueSlider,
} from '../ui';
import {
  Check,
  Choices,
  Heading,
  Link,
  PlayerPanel,
  Toggle,
} from './panel-parts';
import {subtitleChoice} from './settings';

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
/** The timer runs: the minutes left are none of the choices. */
const SLEEP_RUNNING = -2;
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
  /** The subtitles the file itself holds. */
  fileSubtitles: AudioTrack[];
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
  setSpeed: (speed: number) => void;
  setQuality: (height: number) => void;
  openSubtitles: () => void;
  screenshot: () => void;
  openSubtitleList: () => void;
  copySubtitle: () => void;
  reload: () => void;
  /** Reloads for a choice made here: the panel stays. */
  apply: () => void;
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
  /** The speed played at, and the heights the video has with the one
   * chosen, 0 for automatic. */
  speed: number;
  qualities: Quality[];
  maxHeight: number;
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
  const codecsOpen = signal(false);
  return (
    <PlayerPanel title={tr('More settings')} onClose={a.close}>
      <Scroll
        smoothWheel={smoothWheel()}
        style={{flex: 1}}
        contentStyle={{paddingBottom: space.lg}}
      >
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            gap: space.sm,
            paddingHorizontal: space.md,
            paddingTop: space.xs,
          }}
        >
          <If when={windowFrame}>
            <Toggle
              label={tr('Keep window on top')}
              icon="pushPin"
              on={s().pinned}
              onPress={a.togglePinned}
            />
          </If>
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
        <If when={isPhone()}>
          <Choices
            icon="gauge"
            label={tr('Speed')}
            items={speeds().map(v => ({value: v, title: `${v}X`}))}
            value={props.speed}
            onPick={a.setSpeed}
          />
        </If>
        <Choices
          icon="sealCheck"
          label={tr('Quality')}
          items={[
            {value: 0, title: tr('Auto')},
            ...props.qualities.map(q => ({value: q.height, title: q.label})),
          ]}
          value={props.maxHeight}
          onPick={a.setQuality}
        />
        <Choices
          icon="arrowsOut"
          label={tr('Aspect ratio')}
          items={FITS.map(f => ({value: f.value, title: tr(f.label)}))}
          value={s().fit}
          onPick={a.setFit}
        />
        <Choices
          icon="arrowClockwise"
          label={tr('Rotate')}
          items={ROTATIONS.map(r => ({value: r, title: `${r}°`}))}
          value={s().rotation}
          onPick={a.setRotation}
        />
        <Choices
          icon="magnifyingGlassPlus"
          label={tr('Zoom')}
          items={ZOOMS.map(z => ({
            value: z,
            title: z === 1 ? tr('Original size') : `${z}x`,
          }))}
          value={s().zoom}
          onPick={a.setZoom}
        />
        <Link
          icon="slidersHorizontal"
          label={tr('Video and A/V sync adjustments')}
          onPress={a.openPictureSettings}
        />
        <Heading text={tr('Sound')} />
        <Choices
          icon="musicNote"
          label={tr('Audio quality')}
          items={AUDIO_QUALITIES.map(q => ({value: q.id, title: tr(q.name)}))}
          value={audioQuality()}
          onPick={id => (useFormats({audio: id}), a.apply())}
        />
        <Choices
          icon="musicNotes"
          label={tr('Dubbed audio')}
          collapsed
          items={DUBBED_AUDIO.map(d => ({value: d.id, title: tr(d.name)}))}
          value={dubbedAudio()}
          onPick={id => (useDubbedAudio(id), a.apply())}
        />
        <If when={props.languages.length > 1}>
          <Choices
            icon="musicNotes"
            label={tr('Audio track')}
            collapsed
            items={languageItems()}
            value={props.languages.find(l => l.selected)?.code ?? ''}
            onPick={code =>
              a.setAudioLanguage(
                props.languages.find(l => l.code === code)?.kind === 'original'
                  ? ''
                  : code,
              )
            }
          />
        </If>
        <If when={props.languages.length <= 1 && s().audioTracks.length > 1}>
          <Choices
            icon="musicNotes"
            label={tr('Audio track')}
            collapsed
            items={s().audioTracks.map(t => ({
              value: t.id,
              title: trackName(t),
            }))}
            value={s().audioTracks.find(t => t.selected)?.id ?? -1}
            onPick={a.setAudioTrack}
          />
        </If>
        <Heading text={tr('Play')} />
        <Choices
          icon="repeat"
          label={tr('Playback order')}
          items={PLAY_ORDERS.map(o => ({value: o, title: playOrderNames()[o]}))}
          value={playOrder()}
          onPick={usePlayOrder}
        />
        <Choices
          icon="moonStars"
          label={
            s().sleep > 0
              ? tr('Sleep timer (pauses in {0} min)', s().sleep)
              : tr('Sleep timer')
          }
          items={[
            {value: SLEEP_OFF, title: tr('Off')},
            {value: SLEEP_AFTER, title: tr('After the current video')},
            ...SLEEP_MINUTES.map(m => ({value: m, title: tr('{0} min', m)})),
          ]}
          value={s().sleep > 0 ? SLEEP_RUNNING : s().sleep}
          onPick={a.setSleep}
        />
        <Choices
          icon="filmStrip"
          label={tr('Playback strategy')}
          items={STRATEGIES.map(st => ({value: st.id, title: tr(st.name)}))}
          value={strategy()}
          onPick={id => (useFormats({strategy: id}), a.apply())}
        />
        <Link
          icon="prohibit"
          label={tr('Disabled video codecs')}
          detail={codecs() || tr('None')}
          onPress={() => codecsOpen.set(true)}
        />
        <Link
          icon="subtitles"
          label={tr('Subtitles')}
          detail={subtitleChoice()}
          onPress={a.openSubtitles}
        />
        <Heading text={tr('Tools')} />
        <Link
          icon="camera"
          label={tr('Screenshot (S)')}
          detail={tr(
            'Saved to Pictures\\Lumtub and copied to the clipboard',
          ).replace('\\', platform.os === 'windows' ? '\\' : '/')}
          opens={false}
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
        <Link
          icon="copy"
          label={keyNames(tr('Copy current subtitle (Ctrl+C)'))}
          opens={false}
          onPress={a.copySubtitle}
        />
        <Link
          icon="arrowsClockwise"
          label={tr('Reload video')}
          detail={tr('Reload from current position')}
          opens={false}
          onPress={a.reload}
        />
        <Link
          icon="keyboard"
          label={tr('Keyboard shortcuts')}
          onPress={a.openShortcuts}
        />
      </Scroll>
      <CodecsDialog
        open={codecsOpen()}
        onClose={() => codecsOpen.set(false)}
        onChanged={a.apply}
      />
    </PlayerPanel>
  );
}

/** The codecs never picked (`pickDisabledCodecs`): what is ticked counts
 * once confirmed. */
function CodecsDialog(props: {
  open: boolean;
  onClose: () => void;
  onChanged: () => void;
}) {
  const off = signal<string[]>([]);
  effect(() => {
    if (props.open) off.set(untracked(formatStatus).disabled);
  });
  const done = () => {
    const before = formatStatus().disabled;
    const same =
      before.length === off().length && before.every(c => off().includes(c));
    if (!same && disableCodecs(off())) props.onChanged();
    props.onClose();
  };
  return (
    <Modal
      open={props.open}
      title={tr('Disabled video codecs')}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
          <Button
            label={tr('OK')}
            variant="primary"
            onPress={() => dismiss(done)}
          />
        </>
      }
    >
      <Text class="text-muted-foreground" style={{fontSize: type.body}}>
        {tr('Once disabled, no playback strategy picks that codec.')}
      </Text>
      <Each of={[...CODECS]}>
        {codec => (
          <Check
            label={codec().name}
            on={off().includes(codec().id)}
            onChange={on =>
              off.set(
                on
                  ? [...off(), codec().id]
                  : off().filter(c => c !== codec().id),
              )
            }
          />
        )}
      </Each>
    </Modal>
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
    <View style={{paddingHorizontal: space.lg, paddingTop: space.md}}>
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
      <Scroll
        smoothWheel={smoothWheel()}
        style={{flex: 1}}
        contentStyle={{paddingBottom: space.lg}}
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
        <View
          style={{
            gap: space.sm,
            paddingHorizontal: space.lg,
            paddingVertical: space.md,
          }}
        >
          <Text
            class="text-popover-foreground"
            style={{fontSize: type.body, fontWeight: '500'}}
          >
            {tr('Area')}
          </Text>
          <Chips
            items={[...DANMAKU_AREAS]}
            label={a => tr(a.name)}
            selected={a => a.value === area()}
            disabled={() => !s().enabled}
            onPick={a => save({area: a.value})}
          />
        </View>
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
        <Check
          label={tr('Merge repeated messages')}
          detail={tr(
            'A message said again while it crosses is counted on the first one, such as "nice ×3"',
          )}
          on={danmakuMerge()}
          disabled={!s().enabled}
          onChange={on => useSwitch(danmakuMerge, on)}
        />
      </Scroll>
    </PlayerPanel>
  );
}
