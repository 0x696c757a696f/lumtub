// The colours of the app's own look: the ready-made ones as cards on the
// Skins page (lib/ui/theme_preset_card.dart), and the page that picks any
// other (`openColorSelect`).
import {colorScheme, computed, signal, Text, View} from 'nsh';
import {
  ACCENT_STYLES,
  ACCENTS,
  accent,
  darkChoice,
  PRESETS,
  presetApplied,
  systemAccent,
  THEME_MODES,
  type ThemeMode,
  useAccent,
  useDark,
  usePreset,
} from '../app/appearance';
import {tr} from '../app/l10n';
import {m3Scheme} from '../app/m3';
import {
  Button,
  dismiss,
  Icon,
  LookCard,
  Meter,
  Modal,
  OnOff,
  Panel,
  Pressable,
  space,
  TextField,
  TickBox,
  type,
  ValueSlider,
} from '../ui';
import {themeModeNames} from './look-settings';
import {type Entry, headerEntry} from './setting-section';
import {PlainRow, SettingRow} from './setting-tiles';

/** Picks a colour by its red, green and blue (`SlideColorPicker`);
 * [onDone] gets it, nothing when cancelled. */
function ColorPicker(props: {color: number; onDone: (rgb?: number) => void}) {
  const rgb = signal(props.color);
  const hex = signal(props.color.toString(16).padStart(6, '0').toUpperCase());
  const channel = (shift: number) => (rgb() >> shift) & 0xff;
  const move = (shift: number, value: number) => {
    const next = (rgb() & ~(0xff << shift)) | (Math.round(value) << shift);
    rgb.set(next);
    hex.set(next.toString(16).padStart(6, '0').toUpperCase());
  };
  const typed = (text: string) => {
    const clean = text.replace(/[^0-9a-fA-F]/g, '').slice(0, 6);
    hex.set(clean);
    if (clean.length === 6) rgb.set(parseInt(clean, 16));
  };
  return (
    <Modal
      open
      width={360}
      title={tr('Custom color')}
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
            onPress={() => dismiss(() => props.onDone(rgb()))}
          />
        </>
      }
    >
      <View style={{gap: space.md}}>
        <View
          style={{
            height: 100,
            backgroundColor: `#${rgb().toString(16).padStart(6, '0')}`,
          }}
        />
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            alignSelf: 'center',
            gap: space.xs,
          }}
        >
          <Text class="text-muted-foreground" style={{fontSize: type.title}}>
            #
          </Text>
          <View style={{width: 120}}>
            <TextField bare label="#" value={hex()} onChange={typed} />
          </View>
        </View>
        <Each
          of={
            [
              ['R', 16],
              ['G', 8],
              ['B', 0],
            ] as [string, number][]
          }
        >
          {row => (
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
              }}
            >
              <Text class="text-popover-foreground" style={{width: 16}}>
                {row()[0]}
              </Text>
              <ValueSlider
                label={row()[0]}
                value={channel(row()[1])}
                min={0}
                max={255}
                step={1}
                onChange={v => move(row()[1], v)}
                onChangeEnd={v => move(row()[1], v)}
              />
              <Text
                class="text-popover-foreground"
                style={{width: 40, fontVariant: ['tabular-nums']}}
              >
                {String(channel(row()[1]))}
              </Text>
            </View>
          )}
        </Each>
      </View>
    </Modal>
  );
}

/** One side of a preset's card: a page with its title, a card and two
 * buttons, in the colours of [roles]. */
function PresetSide(props: {roles: Record<string, string>}) {
  const bar = (
    role: string,
    width: number | undefined,
    height: number,
    radius: number,
    opacity = 1,
  ) => (
    <View
      style={{
        width,
        flex: width === undefined ? 1 : undefined,
        height,
        borderRadius: radius,
        backgroundColor: props.roles[role],
        opacity,
      }}
    />
  );
  return (
    <View
      style={{
        flex: 1,
        padding: space.sm,
        backgroundColor: props.roles['m3-surface'],
      }}
    >
      {bar('m3-on-surface', 30, 6, 2, 0.7)}
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.xs,
          height: 22,
          marginTop: space.xs,
          padding: space.xs,
          borderRadius: 4,
          backgroundColor: props.roles['m3-surface-container'],
        }}
      >
        {bar('m3-primary-container', 14, 14, 2)}
        {bar('m3-outline-variant', undefined, 4, 2)}
      </View>
      <View style={{flex: 1}} />
      <View style={{flexDirection: 'row', gap: space.xs}}>
        {bar('m3-primary', 28, 12, 6)}
        {bar('m3-secondary-container', 18, 12, 6)}
      </View>
    </View>
  );
}

/** The app's own look in one ready-made colour each (`ThemePresetCard`),
 * light and dark side by side. */
export function PresetCards() {
  return (
    <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}>
      <Each of={PRESETS}>
        {(preset, i) => {
          const scheme = computed(() =>
            m3Scheme(preset().seed, preset().style, preset().black),
          );
          return (
            <LookCard
              name={tr(preset().name)}
              width={150}
              height={84}
              selected={presetApplied(i())}
              onPress={() => usePreset(i())}
            >
              <View style={{flex: 1, flexDirection: 'row'}}>
                <PresetSide roles={scheme().light} />
                <PresetSide roles={scheme().dark} />
              </View>
            </LookCard>
          );
        }}
      </Each>
    </View>
  );
}

/** A colour to choose, shown by the scheme it makes on the page's side
 * (`ColorPalette`): its accent over two of its other colours, in a round
 * patch, with its name under it. */
function PaletteChoice(props: {
  rgb: number;
  label: string;
  selected: boolean;
  onPress: () => void;
}) {
  const roles = computed(
    () => m3Scheme(props.rgb, accent().variant)[colorScheme()],
  );
  const part = (role: string) => (
    <View style={{flex: 1, backgroundColor: roles()[role]}} />
  );
  return (
    <Pressable
      look="plain"
      role="radio"
      accessibilityLabel={props.label}
      accessibilityState={{checked: props.selected}}
      onPress={props.onPress}
      style={{alignItems: 'center', gap: space.xs}}
    >
      <View
        style={{
          width: 50,
          height: 50,
          padding: 6,
          borderRadius: 10,
          backgroundColor: roles()['m3-inverse-on-surface'],
        }}
      >
        <View style={{flex: 1, borderRadius: 19, overflow: 'hidden'}}>
          {part('m3-primary')}
          <View style={{flex: 1, flexDirection: 'row'}}>
            {part('m3-tertiary')}
            {part('m3-primary-container')}
          </View>
        </View>
        <If when={props.selected}>
          <View
            style={{
              position: 'absolute',
              top: 13.5,
              left: 13.5,
              width: 23,
              height: 23,
              borderRadius: 11.5,
              alignItems: 'center',
              justifyContent: 'center',
              backgroundColor: roles()['m3-surface-container'],
            }}
          >
            <Icon name="check" size={12} color={roles()['m3-primary']} />
          </View>
        </If>
      </View>
      <Text
        class={props.selected ? 'text-foreground' : 'text-muted-foreground'}
        style={{fontSize: type.caption, lineHeight: 17}}
      >
        {props.label}
      </Text>
    </Pressable>
  );
}

/** The colours offered, and one of the user's own. */
function PaletteRow() {
  const picking = signal(false);
  return (
    <>
      <View
        role="radiogroup"
        accessibilityLabel={tr('Custom color')}
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          justifyContent: 'center',
          columnGap: 22,
          rowGap: 18,
          padding: space.md,
        }}
      >
        <PaletteChoice
          rgb={accent().custom}
          label={tr('Custom')}
          selected={accent().on && accent().index < 0}
          onPress={() => picking.set(true)}
        />
        <Each of={ACCENTS}>
          {(choice, i) => (
            <PaletteChoice
              rgb={choice().rgb}
              label={tr(choice().name)}
              selected={accent().on && accent().index === i()}
              onPress={() => useAccent({on: true, system: false, index: i()})}
            />
          )}
        </Each>
      </View>
      <If when={picking()}>
        <ColorPicker
          color={accent().custom}
          onDone={rgb => {
            picking.set(false);
            if (rgb != null)
              useAccent({on: true, system: false, index: -1, custom: rgb});
          }}
        />
      </If>
    </>
  );
}

/** How the colours look on the app's parts; nothing in it can be used. */
function Preview() {
  return (
    <View
      importantForAccessibility="no-hide-descendants"
      style={{pointerEvents: 'none', paddingHorizontal: space.lg}}
    >
      <Panel>
        <View style={{gap: space.xs}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.title, lineHeight: 24, fontWeight: '600'}}
          >
            {tr('Title text')}
          </Text>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, lineHeight: 20}}
          >
            {tr('Secondary text')}
          </Text>
        </View>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: space.sm,
          }}
        >
          <Button label={tr('Subscriptions')} variant="primary" />
          <Button label={tr('Favorites')} variant="primary" />
          <Button label={tr('Share')} />
          <OnOff label={tr('Preview')} checked onChange={() => {}} />
        </View>
        <Meter value={0.6} height={4} />
      </Panel>
    </View>
  );
}

/** Custom color (`openColorSelect`): light or dark, the palette's style,
 * the accent of Windows or one of the colours, and what they look like. */
export function colorEntries(): Entry[] {
  const given = systemAccent() >= 0;
  const follow = () => useAccent({on: true, system: !accent().system});
  return [
    headerEntry(tr('Custom')),
    {
      title: tr('Theme mode'),
      row: () => (
        <SettingRow
          icon="flashlight"
          title={tr('Theme mode')}
          pick={{
            // A schedule is set on the Skins page; here it is only shown.
            items: THEME_MODES.filter(
              (mode, i) => i < 3 || mode === darkChoice().mode,
            ).map(mode => ({
              value: mode,
              title: themeModeNames()[mode],
            })),
            value: darkChoice().mode,
            onChange: mode => useDark({mode: mode as ThemeMode}),
          }}
        />
      ),
    },
    {
      title: tr('Palette style'),
      row: () => (
        <SettingRow
          icon="palette"
          title={tr('Palette style')}
          pick={{
            items: ACCENT_STYLES.map(s => ({value: s.id, title: tr(s.name)})),
            value: accent().variant,
            onChange: variant => useAccent({variant}),
          }}
        />
      ),
    },
    {
      title: tr('Follow Windows accent color'),
      row: () => (
        <PlainRow
          faint
          role="checkbox"
          leading={
            <View style={{paddingHorizontal: 7}}>
              <TickBox checked={accent().system} />
            </View>
          }
          title={tr('Follow Windows accent color')}
          subtitle={
            systemAccent() >= 0
              ? tr('Change it in Windows Settings › Personalization › Colors')
              : tr("Couldn't read the system accent color")
          }
          checked={accent().system}
          disabled={systemAccent() < 0}
          onPress={follow}
        />
      ),
    },
    ...(accent().system && given
      ? []
      : [{title: tr('Custom color'), row: () => <PaletteRow />}]),
    headerEntry(tr('Preview')),
    {title: tr('Preview'), row: () => <Preview />},
  ];
}
