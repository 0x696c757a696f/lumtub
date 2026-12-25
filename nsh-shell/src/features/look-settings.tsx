// The rows that change how the whole app looks, for the Appearance group
// and the Skins page (lib/ui/pages/settings_sections.dart, skins_page.dart):
// light and dark, the warm light, and what shows through the window.
import {platform, signal, Text, View} from 'nsh';
import {WarmLight} from 'lumtub-native';
import {
  darkChoice,
  EYE_CARE,
  type EyeCare,
  sunLabel,
  THEME_MODES,
  type ThemeMode,
  useDark,
  useWarm,
  warmChoice,
} from '../app/appearance';
import {
  glassBlur,
  glassClarity,
  glassOn,
  glassState,
  glassWhole,
  useGlass,
} from '../app/glass';
import {windowFrame} from '../app/form';
import {tr} from '../app/l10n';
import {tv} from '../app/tv';
import {Button, Chips, Choice, dismiss, Icon, Modal, space, type} from '../ui';
import {type Entry, headerEntry, tipEntry} from './setting-section';
import {PlainRow, SettingRow, SlideRow, SwitchRow} from './setting-tiles';

const HOURS = Array.from({length: 24}, (_, h) => ({
  value: String(h),
  title: `${h}:00`,
}));

const hoursLabel = (start: number, end: number) =>
  tr('{0}:00 to {1}:00', start, end);

/** Asks for a span of hours, which may run through midnight
 * (`_pickHours`); [onDone] gets it, nothing when cancelled. */
function HoursDialog(props: {
  title: string;
  start: number;
  end: number;
  onDone: (hours?: [start: number, end: number]) => void;
}) {
  const start = signal(props.start);
  const end = signal(props.end);
  const hour = (word: string, at: typeof start) => (
    <>
      <Text
        class="text-popover-foreground"
        style={{fontSize: type.body, lineHeight: 20}}
      >
        {word}
      </Text>
      <Choice
        label={`${props.title} · ${word}`}
        items={HOURS}
        value={String(at())}
        onChange={v => at.set(Number(v))}
      />
    </>
  );
  return (
    <Modal
      open
      title={props.title}
      onClose={() => props.onDone()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onDone())}
          />
          <Button
            label={tr('OK')}
            variant="primary"
            onPress={() => dismiss(() => props.onDone([start(), end()]))}
          />
        </>
      }
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        {hour(tr('From'), start)}
        <View style={{width: space.xs}} />
        {hour(tr('to'), end)}
      </View>
    </Modal>
  );
}

/** The theme modes' names (`themeModes` and the two schedules). */
export const themeModeNames = (): Record<ThemeMode, string> => ({
  system: tr('Follow system'),
  light: tr('Light'),
  dark: tr('Dark'),
  sun: tr('Dark from sunset to sunrise'),
  hours: tr('Dark during set hours'),
});

/** The theme mode now, as its row says it (`_darkLabel`). */
function darkLabel(): string {
  const {mode, darkStart, darkEnd} = darkChoice();
  if (mode === 'sun')
    return tr('Dark from sunset to sunrise ({0})', sunLabel());
  if (mode === 'hours')
    return tr('Dark from {0}', hoursLabel(darkStart, darkEnd));
  return themeModeNames()[mode];
}

/** The dark hours, asked for when they are chosen and from their own row. */
function DarkHours(props: {onDone: () => void}) {
  return (
    <HoursDialog
      title={tr('Dark hours')}
      start={darkChoice().darkStart}
      end={darkChoice().darkEnd}
      onDone={hours => {
        props.onDone();
        if (hours)
          useDark({mode: 'hours', darkStart: hours[0], darkEnd: hours[1]});
      }}
    />
  );
}

function ThemeModeRow() {
  const asking = signal(false);
  return (
    <>
      <SettingRow
        icon="sunHorizon"
        title={tr('Theme mode')}
        subtitle={darkLabel()}
        pick={{
          items: THEME_MODES.map(m => ({value: m, title: themeModeNames()[m]})),
          value: darkChoice().mode,
          onChange: mode =>
            mode === 'hours'
              ? asking.set(true)
              : useDark({mode: mode as ThemeMode}),
        }}
      />
      <If when={asking()}>
        <DarkHours onDone={() => asking.set(false)} />
      </If>
    </>
  );
}

function DarkHoursRow() {
  const asking = signal(false);
  return (
    <>
      <SettingRow
        icon="clock"
        title={tr('Dark hours')}
        subtitle={hoursLabel(darkChoice().darkStart, darkChoice().darkEnd)}
        onPress={() => asking.set(true)}
      />
      <If when={asking()}>
        <DarkHours onDone={() => asking.set(false)} />
      </If>
    </>
  );
}

/** Light, dark or following the system, the sun or set hours, and the hours
 * when they are set (`themeModeTiles`). */
export function themeModeEntries(): Entry[] {
  return [
    {title: tr('Theme mode'), row: () => <ThemeModeRow />},
    ...(darkChoice().mode === 'hours'
      ? [{title: tr('Dark hours'), row: () => <DarkHoursRow />}]
      : []),
  ];
}

/** Eye comfort's choices with their names (`EyeCare`). */
const eyeCareNames = (): Record<EyeCare, string> => ({
  off: tr('Close'),
  always: tr('Always on'),
  sun: tr('Sunset to sunrise'),
  hours: tr('Set hours'),
});

/** When the warm light is on, as its row says it (`_eyeCareLabel`). */
function eyeCareLabel(): string {
  const {eyeCare, eyeCareStart, eyeCareEnd} = warmChoice();
  if (eyeCare === 'hours') return hoursLabel(eyeCareStart, eyeCareEnd);
  if (eyeCare === 'sun') return tr('Sunset to sunrise ({0})', sunLabel());
  return eyeCareNames()[eyeCare];
}

/** The warm light's hours, asked for when they are chosen and from their
 * own row. */
function WarmHours(props: {onDone: () => void}) {
  return (
    <HoursDialog
      title={tr('Warm light hours')}
      start={warmChoice().eyeCareStart}
      end={warmChoice().eyeCareEnd}
      onDone={hours => {
        props.onDone();
        if (hours)
          useWarm({
            eyeCare: 'hours',
            eyeCareStart: hours[0],
            eyeCareEnd: hours[1],
          });
      }}
    />
  );
}

function WarmRow() {
  const asking = signal(false);
  return (
    <>
      <SettingRow
        icon="eye"
        title={tr('Warm light')}
        subtitle={tr(
          'Now: {0}. Lays a warm light over the whole window, video included, with less blue; black stays black and white turns warm like paper',
          eyeCareLabel(),
        )}
        pick={{
          items: EYE_CARE.map(e => ({value: e, title: eyeCareNames()[e]})),
          value: warmChoice().eyeCare,
          onChange: when =>
            when === 'hours'
              ? asking.set(true)
              : useWarm({eyeCare: when as EyeCare}),
        }}
      />
      <If when={asking()}>
        <WarmHours onDone={() => asking.set(false)} />
      </If>
    </>
  );
}

function WarmHoursRow() {
  const asking = signal(false);
  return (
    <>
      <SettingRow
        icon="clock"
        title={tr('Warm light hours')}
        subtitle={hoursLabel(
          warmChoice().eyeCareStart,
          warmChoice().eyeCareEnd,
        )}
        onPress={() => asking.set(true)}
      />
      <If when={asking()}>
        <WarmHours onDone={() => asking.set(false)} />
      </If>
    </>
  );
}

/** The warm light: when, on which hours, and how warm. */
export function warmEntries(): Entry[] {
  const {eyeCare} = warmChoice();
  const kelvin = () => WarmLight.kelvin(warmChoice().warmth);
  return [
    {
      title: tr('Warm light'),
      words: tr(
        'eye care warm blue light night mode night light color temperature',
      ),
      row: () => <WarmRow />,
    },
    ...(eyeCare === 'hours'
      ? [{title: tr('Warm light hours'), row: () => <WarmHoursRow />}]
      : []),
    ...(eyeCare !== 'off'
      ? [
          {
            title: tr('Color temperature'),
            row: () => (
              <SettingRow
                icon="sun"
                title={tr('Color temperature')}
                subtitle={tr(
                  '{0} K, lower is warmer; on a schedule it changes over an hour',
                  kelvin(),
                )}
                slide={{
                  value: Math.round(kelvin() / 100) * 100,
                  min: 1900,
                  max: 6000,
                  step: 100,
                  suffix: ' K',
                  onChange: v => useWarm({warmth: WarmLight.warmth(v)}),
                }}
              />
            ),
          },
        ]
      : []),
  ];
}

/** Whether the window can show what is behind it: a desktop's, or an
 * Android phone's wallpaper, not a TV's (`WindowGlass.possible`). */
export function glassPossible(): boolean {
  return windowFrame || (platform.os === 'android' && !tv());
}

export const glassTitle = () =>
  platform.os === 'android'
    ? tr('See the wallpaper through the app')
    : tr('See the desktop through the window');

function glassNote(): string {
  if (!glassOn())
    return tr(
      'The desktop shows through the frame round the pages, as through Windows 7 glass, in the colors of any skin.',
    );
  if (glassState().restart)
    return tr('Takes effect the next time Lumtub starts.');
  if (!glassState().shown)
    return tr(
      'This desktop cannot show what is behind a window: it needs a compositor.',
    );
  if (glassBlur() && !glassState().blurred)
    return tr(
      'This desktop cannot blur what is behind; the window is only see-through.',
    );
  return tr('The desktop shows through the window.');
}

/** What shows through the window, under any skin (`windowGlassTiles`):
 * nothing where the window cannot be seen through. */
export function glassEntries(): Entry[] {
  if (!glassPossible()) return [];
  return [
    headerEntry(tr('Window transparency')),
    {
      title: glassTitle(),
      row: () => (
        <SwitchRow
          icon="browsers"
          title={glassTitle()}
          subtitle={glassNote()}
          checked={glassOn()}
          onChange={on => useGlass({on})}
        />
      ),
    },
    ...(glassOn()
      ? [
          {
            title: tr('Transparency'),
            row: () => (
              <SlideRow
                icon="drop"
                title={tr('Transparency')}
                slide={{
                  value: Math.round(glassClarity() * 100),
                  min: 0,
                  max: 100,
                  step: 5,
                  suffix: '%',
                  onChange: v => useGlass({clarity: v / 100}),
                }}
              />
            ),
          },
          {
            title: tr('Where it is see-through'),
            row: () => (
              <PlainRow
                leading={
                  <Icon name="frameCorners" size={24} tone="muted-foreground" />
                }
                title={tr('Where it is see-through')}
                under={
                  <View style={{paddingTop: space.sm}}>
                    <Chips
                      segmented
                      items={[false, true]}
                      label={whole =>
                        whole ? tr('Whole window') : tr('Frame only')
                      }
                      selected={whole => glassWhole() === whole}
                      onPick={whole => useGlass({whole})}
                    />
                  </View>
                }
              />
            ),
          },
          {
            title: tr('Blur what is behind'),
            row: () => (
              <SwitchRow
                icon="sparkle"
                title={tr('Blur what is behind')}
                subtitle={tr(
                  'Frosted like Windows 7; where the desktop cannot blur, the window is only see-through.',
                )}
                checked={glassBlur()}
                onChange={blur => useGlass({blur})}
              />
            ),
          },
          tipEntry(() =>
            tr(
              'Words stay readable: they glow on the frame, and the glass gets no clearer than text can be read over anything behind it, so with the whole window see-through some skins stay fairly solid. Video is always solid.',
            ),
          ),
        ]
      : []),
  ];
}
