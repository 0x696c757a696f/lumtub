// The sheets that say what the keys, the mouse and a finger do on the
// video (lib/ui/player_shortcuts.dart `showShortcutHelp`, `showMouseHelp`,
// `showGestureHelp`).
import {keymap, signal, Text, View} from 'nsh';
import {keyNames, tr} from '../app/l10n';
import {
  longSeekSeconds,
  MIDDLE_CLICKS,
  middleClick,
  RIGHT_CLICKS,
  rightClick,
  seekSeconds,
  SMALL_PLAYER_SWIPES,
  smallPlayerSwipe,
  volumeStep,
  WHEEL_GESTURES,
  wheelGesture,
} from '../app/preferences';
import {keysOf} from '../app/shortcuts';
import {dismiss, Button, Modal, space, type} from '../ui';

/** Keys or a gesture, and what it does. */
type HelpRow = [string, string];

interface Help {
  title: string;
  rows: HelpRow[];
  /** A second list under its own heading. */
  more?: {title: string; rows: HelpRow[]};
  footer?: string;
}

/** Whether the keys' help is showing. */
export const shortcutHelpOpen = signal(false);

/** The mouse's or the fingers' help, while one is showing. */
const helpShown = signal<Help | null>(null);

const nameOf = (list: readonly {id: string; name: string}[], id: string) =>
  tr(list.find(item => item.id === id)?.name ?? '');

/** Every key and what it does, in display order, with the keys and steps
 * Settings has now (`playerShortcutHelp`); an action without keys is left
 * out. */
export function keyHelp(): HelpRow[] {
  const of = (action: string) =>
    keysOf(action)
      .map(key => keymap.label(key))
      .join(', ');
  const pair = (a: string, b: string) =>
    [of(a), of(b)].filter(keys => keys).join(' / ');
  const one = (action: string, does: string): HelpRow => [of(action), does];
  const rows: HelpRow[] = [
    one('playPause', tr('Play or pause')),
    [
      pair('seekBack', 'seekForward'),
      tr('Seek back or forward {0} seconds', seekSeconds()),
    ],
    [
      pair('longSeekBack', 'longSeekForward'),
      tr('Seek back or forward {0} seconds', longSeekSeconds()),
    ],
    [pair('volumeUp', 'volumeDown'), tr('Volume up/down {0}%', volumeStep())],
    [pair('slower', 'faster'), tr('Slow down or speed up playback')],
    [
      [
        tr('Hold on the video'),
        keysOf('seekForward').includes('right') && keymap.label('right'),
      ]
        .filter(way => way)
        .join(' / '),
      tr('Hold for 2x speed'),
    ],
    [keyNames(tr('Ctrl + wheel')), tr('Slow down or speed up playback')],
    one('mute', tr('Mute')),
    one('fullscreen', tr('Fullscreen')),
    one('exitFullscreen', tr('Exit fullscreen')),
    ...(rightClick() === 'off'
      ? []
      : [
          [
            tr('Right click on the video'),
            nameOf(RIGHT_CLICKS, rightClick()),
          ] as HelpRow,
        ]),
    ...(middleClick() === 'off'
      ? []
      : [
          [
            tr('Middle click on the video'),
            nameOf(MIDDLE_CLICKS, middleClick()),
          ] as HelpRow,
        ]),
    one('next', tr('Next video')),
    one('previous', tr('Previous video')),
    [
      pair('frameBack', 'frameForward'),
      tr('Step back or forward one frame while paused'),
    ],
    ['0 - 9', tr('Jump to 0% - 90% of the video')],
    [pair('start', 'end'), tr('Jump to the start or end')],
    [pair('lineBack', 'lineNext'), tr('Previous or next subtitle line')],
    one('lineReplay', tr('Replay this line')),
    one('lineLoop', tr('Loop this line on or off')),
    one('shadow', tr('Record yourself saying this line')),
    one('linePause', tr('Pause after each line on or off')),
    one('revealTranslation', tr('Show or hide the translation')),
    one('copySubtitle', tr('Copy the current subtitle')),
    one('saveNote', tr('Save a note at this moment')),
    one('theater', tr('Theater mode')),
    one('fillWindow', tr('Fill the window')),
    one('lightsOff', tr('Lights off')),
    one('screenshot', tr('Screenshot')),
    one('stats', tr('Show or hide playback stats')),
    one('captions', tr('Subtitles on or off')),
    [
      pair('captionsBigger', 'captionsSmaller'),
      tr('Larger or smaller subtitles'),
    ],
    one('miniPlayer', tr('Mini player')),
    one('pip', tr('Picture in picture')),
    one('audioOnly', tr('Audio only')),
    one('danmaku', tr('Bullet chat on or off')),
    [pair('chapterBack', 'chapterNext'), tr('Previous or next chapter')],
    [
      [
        of('back'),
        tr('mouse back button'),
        tr('two-finger swipe on a touchpad'),
      ]
        .filter(way => way)
        .join(' / '),
      tr('Go back'),
    ],
    one('search', tr('Search')),
    one('incognito', tr('Incognito mode')),
    [pair('top', 'bottom'), tr('Scroll a list to the top or bottom')],
    [pair('pageUp', 'pageDown'), tr('Scroll a list up or down a page')],
    one('help', tr('Show these shortcuts')),
  ];
  return rows.filter(([keys]) => keys);
}

/** A double tap: its sides step back or forward, its middle plays or
 * pauses. */
const doubleTap = (): HelpRow[] => [
  [tr('Double tap the video'), tr('Play or pause')],
  [
    tr('Double tap the left or right of the video'),
    tr('Seek back or forward {0} seconds', seekSeconds()),
  ],
];

/** What the mouse does over the video on a computer (`playerMouseHelp`). */
export function showMouseHelp(): void {
  helpShown.set({
    title: tr('Mouse and touch on the video'),
    rows: [
      [tr('Click the video'), tr('Play or pause')],
      [tr('Double-click the video'), tr('Enter or leave fullscreen')],
      [tr('Hold on the video'), tr('Hold for 2x speed')],
      [
        tr('Scroll wheel over the video'),
        nameOf(WHEEL_GESTURES, wheelGesture()),
      ],
      [keyNames(tr('Ctrl + wheel')), tr('Slow down or speed up playback')],
      [tr('Right click on the video'), nameOf(RIGHT_CLICKS, rightClick())],
      [tr('Middle click on the video'), nameOf(MIDDLE_CLICKS, middleClick())],
      [tr('Drag the video while it fills the window'), tr('Move the window')],
    ],
    more: {
      title: tr('On a touch screen'),
      rows: [
        [tr('Tap the video'), tr('Show or hide the controls')],
        ...doubleTap(),
        [tr('Hold on the video'), tr('Hold for 2x speed')],
        [
          tr('Swipe left or right'),
          tr('Seek; across the whole picture is up to 3 minutes'),
        ],
        [tr('Swipe up or down'), tr('Left half brightness, right half volume')],
        [
          tr('Pinch with two fingers'),
          tr('Spread: fill the screen; pinch: show the whole picture'),
        ],
      ],
    },
  });
}

/** What a finger does on the video on a phone or tablet
 * (`playerGestureHelp`). */
export function showGestureHelp(): void {
  helpShown.set({
    title: tr('Touch gestures on the video'),
    rows: [
      [tr('Tap the video'), tr('Show or hide the controls')],
      ...doubleTap(),
      [tr('Hold on the video'), tr('Hold for 2x speed')],
      [
        tr('Swipe left or right'),
        tr('Seek; across the whole picture is up to 3 minutes'),
      ],
      [
        tr('Swipe up or down in fullscreen'),
        tr('Left half brightness, right half volume'),
      ],
      [
        tr('Swipe up or down outside fullscreen'),
        nameOf(SMALL_PLAYER_SWIPES, smallPlayerSwipe()),
      ],
      [
        tr('Pinch with two fingers'),
        tr('Spread: fill the screen; pinch: show the whole picture'),
      ],
    ],
    footer: tr(
      'The lock button in fullscreen turns off every gesture until you unlock it',
    ),
  });
}

/** The sheet of the help that is asked for (`_showHelpSheet`): what is
 * done at the left, the keys or the gesture in a box at the right. The
 * app holds one. */
export function ShortcutHelp() {
  const shown = (): Help | null =>
    helpShown() ??
    (shortcutHelpOpen()
      ? {title: tr('Keyboard shortcuts'), rows: keyHelp()}
      : null);
  // What was asked for last stays drawn while the sheet draws back.
  let last: Help | null = null;
  const drawn = (): Help | null => (last = shown() ?? last);
  const close = () => {
    helpShown.set(null);
    shortcutHelpOpen.set(false);
  };
  return (
    <Modal
      as="sheet"
      open={shown() !== null}
      title={drawn()?.title ?? ''}
      width={468}
      onClose={close}
      actions={
        <Button
          label={tr('Close')}
          variant="ghost"
          onPress={() => dismiss(close)}
        />
      }
    >
      <View>
        <Each of={drawn()?.rows ?? []} key={(row: HelpRow) => row.join('\n')}>
          {row => (
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
                paddingVertical: 4,
              }}
            >
              <Text
                class="text-foreground"
                style={{fontSize: type.body, flex: 1}}
              >
                {row()[1]}
              </Text>
              <View
                class="bg-raised"
                style={{
                  flexShrink: 1,
                  maxWidth: '50%',
                  borderRadius: 6,
                  paddingHorizontal: 8,
                  paddingVertical: 4,
                }}
              >
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.caption,
                    fontWeight: '600',
                    textAlign: 'right',
                  }}
                >
                  {row()[0]}
                </Text>
              </View>
            </View>
          )}
        </Each>
        <If when={drawn()?.more}>
          {more => (
            <Text
              class="text-foreground"
              style={{
                fontSize: type.body,
                fontWeight: '600',
                paddingTop: space.md,
              }}
            >
              {more().title}
            </Text>
          )}
        </If>
        <Each
          of={drawn()?.more?.rows ?? []}
          key={(row: HelpRow) => row.join('\n')}
        >
          {row => (
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
                paddingVertical: 4,
              }}
            >
              <Text
                class="text-foreground"
                style={{fontSize: type.body, flex: 1}}
              >
                {row()[1]}
              </Text>
              <View
                class="bg-raised"
                style={{
                  flexShrink: 1,
                  maxWidth: '50%',
                  borderRadius: 6,
                  paddingHorizontal: 8,
                  paddingVertical: 4,
                }}
              >
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.caption,
                    fontWeight: '600',
                    textAlign: 'right',
                  }}
                >
                  {row()[0]}
                </Text>
              </View>
            </View>
          )}
        </Each>
        <If when={drawn()?.footer}>
          {footer => (
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, paddingTop: space.md}}
            >
              {footer()}
            </Text>
          )}
        </If>
      </View>
    </Modal>
  );
}
