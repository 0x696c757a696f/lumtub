// Settings › Customize shortcuts (lib/ui/shortcut_settings.dart): the keys of
// every action, each of which can be taken away, added to and put back.
import {
  cleanup,
  effect,
  type KeyEvent,
  keymap,
  signal,
  Text,
  View,
  type ViewRef,
} from 'nsh';
import {Shortcuts} from 'lumtub-native';
import {tr} from '../app/l10n';
import {
  longSeekSeconds,
  seekSeconds,
  useShortcut,
  useShortcutReset,
  volumeStep,
} from '../app/preferences';
import {keyboardControls} from '../app/preferences';
import {keysOf, recordingKey, shortcutKeys} from '../app/shortcuts';
import {Button, dismiss, Modal, space, type} from '../ui';
import {SettingRow} from './setting-tiles';

/** The panel's width where it is a dialog, its sides included. */
const WIDTH = 520 + 2 * space.xl;
/** The height of a key in its box. */
const KEY = 28;

/** Every action in the Flutter app's order, with where it works and its
 * default keys. */
const ACTIONS = Shortcuts.keys('');

/** What each action does, in words (`shortcutActionLabel`). */
function shortcutNames(): {action: string; title: string; page: boolean}[] {
  const names: Record<string, string> = {
    playPause: tr('Play or pause'),
    seekBack: tr('Back {0} s', seekSeconds()),
    seekForward: tr('Forward {0} s', seekSeconds()),
    longSeekBack: tr('Back {0} s', longSeekSeconds()),
    longSeekForward: tr('Forward {0} s', longSeekSeconds()),
    volumeUp: tr('Volume up {0}%', volumeStep()),
    volumeDown: tr('Volume down {0}%', volumeStep()),
    mute: tr('Mute'),
    slower: tr('Slow down playback'),
    faster: tr('Speed up playback'),
    fullscreen: tr('Fullscreen'),
    exitFullscreen: tr('Exit fullscreen'),
    previous: tr('Previous video'),
    next: tr('Next video'),
    frameBack: tr('Previous frame'),
    frameForward: tr('Next frame'),
    start: tr('Start'),
    end: tr('End'),
    lineBack: tr('Previous line'),
    lineNext: tr('Next line'),
    lineReplay: tr('Replay this line'),
    lineLoop: tr('Loop this line on or off'),
    shadow: tr('Record yourself saying this line'),
    linePause: tr('Pause after each line on or off'),
    revealTranslation: tr('Show or hide the translation'),
    copySubtitle: tr('Copy the current subtitle'),
    saveNote: tr('Save a note at this moment'),
    theater: tr('Theater mode'),
    fillWindow: tr('Fill the window'),
    lightsOff: tr('Lights off'),
    screenshot: tr('Screenshot'),
    stats: tr('Show or hide playback stats'),
    captions: tr('Subtitles on or off'),
    captionsBigger: tr('Larger subtitles'),
    captionsSmaller: tr('Smaller subtitles'),
    miniPlayer: tr('Mini player'),
    pip: tr('Picture in picture'),
    audioOnly: tr('Audio only'),
    danmaku: tr('Bullet chat on or off'),
    chapterBack: tr('Previous chapter'),
    chapterNext: tr('Next chapter'),
    search: tr('Search'),
    incognito: tr('Incognito mode'),
    back: tr('Go back'),
    top: tr('Scroll to the top'),
    bottom: tr('Scroll to the bottom'),
    pageDown: tr('Scroll down a page'),
    pageUp: tr('Scroll up a page'),
    help: tr('Keyboard shortcuts'),
  };
  return ACTIONS.map(a => ({
    action: a.action,
    title: names[a.action] ?? a.action,
    page: a.page,
  }));
}

/** Keys that are only held with another. */
const HELD = ['Shift', 'Control', 'Alt', 'Meta', 'AltGraph', 'CapsLock'];

/** Waits for one key, with any modifiers held; the next key pressed is the
 * answer, Escape included (`_KeyCapture`). */
function KeyCapture(props: {onDone: (key?: string) => void}) {
  let catcher: ViewRef | undefined;
  /** A key was pressed that stays as it is. */
  const fixed = signal(false);
  const take = (e: KeyEvent) => {
    const {control, alt, shift, platform} = e.modifiers;
    const key = Shortcuts.pressed(e.key, e.code, control, alt, shift, platform);
    if (key) dismiss(() => props.onDone(key));
    else if (!HELD.includes(e.key)) fixed.set(true);
  };
  effect(() => {
    recordingKey.set(true);
    queueMicrotask(() => catcher?.focus());
  });
  cleanup(() => recordingKey.set(false));
  return (
    <Modal
      open
      title={tr('Press a key')}
      onClose={() => props.onDone()}
      actions={
        <Button
          label={tr('Cancel')}
          variant="ghost"
          onPress={() => dismiss(() => props.onDone())}
        />
      }
    >
      <View
        ref={node => (catcher = node)}
        focusable
        captureKeys="all"
        accessibilityLabel={tr('Press the key or key combination to use.')}
        onKeyDown={take}
        onPress={() => catcher?.focus()}
      >
        <Text
          class="text-popover-foreground"
          style={{fontSize: type.body, lineHeight: 20}}
        >
          {fixed()
            ? tr('0-9 and the media keys stay as they are; press another key.')
            : tr('Press the key or key combination to use.')}
        </Text>
      </View>
    </Modal>
  );
}

/** One key of an action in its box, with the way to take it away. */
function KeyChip(props: {name: string; onRemove: () => void}) {
  return (
    <View
      class="bg-chip border border-chip-border rounded-(--radius)"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        height: KEY,
        paddingStart: space.md,
      }}
    >
      <Text
        class="text-chip-foreground"
        style={{fontSize: type.caption, lineHeight: 16, fontWeight: '600'}}
      >
        {props.name}
      </Text>
      <Button
        label={`${tr('Remove')} ${props.name}`}
        icon="x"
        iconOnly
        variant="ghost"
        size="sm"
        onPress={props.onRemove}
      />
    </View>
  );
}

function ActionRow(props: {action: string; title: string; onAdd: () => void}) {
  const keys = () => keysOf(props.action);
  const untouched = () => {
    const own = ACTIONS.find(a => a.action === props.action)?.keys ?? [];
    return own.length === keys().length && own.every(k => keys().includes(k));
  };
  return (
    <View
      style={{flexDirection: 'row', alignItems: 'center', paddingVertical: 2}}
    >
      <Text
        class="text-foreground"
        style={{flex: 1, fontSize: type.body, lineHeight: 20}}
      >
        {props.title}
      </Text>
      <View
        style={{
          flex: 1,
          flexDirection: 'row',
          alignItems: 'center',
        }}
      >
        <View
          style={{
            flexShrink: 1,
            flexDirection: 'row',
            flexWrap: 'wrap',
            gap: space.xs,
          }}
        >
          <Each of={keys()} key={key => key}>
            {key => (
              <KeyChip
                name={keymap.label(key())}
                onRemove={() =>
                  useShortcut(
                    props.action,
                    keys().filter(k => k !== key()),
                  )
                }
              />
            )}
          </Each>
        </View>
        <Button
          label={tr('Add a key')}
          accessibilityLabel={`${tr('Add a key')}: ${props.title}`}
          icon="plus"
          iconOnly
          variant="ghost"
          size="sm"
          onPress={props.onAdd}
        />
        <Button
          label={tr('Reset')}
          accessibilityLabel={`${tr('Reset')}: ${props.title}`}
          icon="arrowCounterClockwise"
          iconOnly
          variant="ghost"
          size="sm"
          disabled={untouched()}
          onPress={() => useShortcutReset(props.action)}
        />
      </View>
    </View>
  );
}

/** The keys of every action in a panel (`showShortcutSettings`). */
function ShortcutSettings(props: {onDone: () => void}) {
  /** The action a key is asked for. */
  const asked = signal('');
  /** Which action the last key was taken from. */
  const note = signal('');
  const add = (key?: string) => {
    const action = asked();
    asked.set('');
    if (!key || keysOf(action).includes(key)) return;
    const all = shortcutKeys();
    const page = all.find(a => a.action === action)?.page;
    const from = all.find(a => a.page === page && a.keys.includes(key));
    useShortcut(action, [...keysOf(action), key]);
    note.set(
      from
        ? tr(
            '{0} was taken from "{1}"',
            keymap.label(key),
            shortcutNames().find(n => n.action === from.action)?.title ?? '',
          )
        : '',
    );
  };
  return (
    <>
      <Modal
        as="sheet"
        open
        title={tr('Customize shortcuts')}
        width={WIDTH}
        onClose={props.onDone}
        actions={
          <>
            <Button
              label={tr('Reset all')}
              variant="ghost"
              disabled={ACTIONS.every(({action, keys}) => {
                const now = keysOf(action);
                return now.join() === keys.join();
              })}
              onPress={() => (note.set(''), useShortcutReset())}
            />
            <Button
              label={tr('Done')}
              variant="primary"
              onPress={() => dismiss(props.onDone)}
            />
          </>
        }
      >
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 16}}
        >
          {tr('0-9 and the media keys stay as they are.')}
        </Text>
        <If when={note()}>
          <Text
            role="status"
            class="text-primary"
            style={{
              fontSize: type.caption,
              lineHeight: 16,
              marginTop: space.sm,
            }}
          >
            {note()}
          </Text>
        </If>
        <View style={{height: space.sm}} />
        <Each of={[false, true]}>
          {page => (
            <View>
              <Text
                role="header"
                class="text-foreground"
                style={{
                  fontSize: type.body,
                  lineHeight: 20,
                  fontWeight: '600',
                  paddingTop: space.md,
                  paddingBottom: space.xs,
                }}
              >
                {page() ? tr('Every page') : tr('Player')}
              </Text>
              <Each
                of={shortcutNames().filter(entry => entry.page === page())}
                key={entry => entry.action}
              >
                {entry => (
                  <ActionRow
                    action={entry().action}
                    title={entry().title}
                    onAdd={() => (note.set(''), asked.set(entry().action))}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </Modal>
      <If when={asked()}>
        <KeyCapture onDone={add} />
      </If>
    </>
  );
}

/** The row that opens them. */
export function ShortcutsRow() {
  const open = signal(false);
  return (
    <>
      <SettingRow
        icon="keyboard"
        title={tr('Customize shortcuts')}
        disabled={!keyboardControls()}
        onPress={() => open.set(true)}
      />
      <If when={open()}>
        <ShortcutSettings onDone={() => open.set(false)} />
      </If>
    </>
  );
}
