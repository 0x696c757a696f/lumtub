import {colorScheme, signal, Text, View, Scroll} from 'nsh';
import {Accent} from 'lumtub-native';
import {
  ACCENT_STYLES,
  ACCENTS,
  accent,
  systemAccent,
  useAccent,
} from '../app/appearance';
import {tr} from '../app/l10n';
import {
  Button,
  Meter,
  Modal,
  OnOff,
  Panel,
  Picker,
  space,
  Swatch,
  TextField,
  type,
  ValueSlider,
} from '../ui';
import {SettingRow} from './settings';

/** The accent of seed [rgb] under palette style [variant], on the page shown. */
export function shown(rgb: number, variant = accent().variant): number {
  const primary = Accent.primary(rgb, variant, colorScheme() === 'dark');
  return primary < 0 ? rgb : primary;
}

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
            onPress={() => props.onDone()}
          />
          <Button
            label={tr('OK')}
            variant="primary"
            onPress={() => props.onDone(rgb())}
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
        <TextField label="#" value={hex()} onChange={typed} />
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

/** Custom color (`openColorSelect`): the palette style, following Windows'
 * accent, the colours to choose from and a preview. */
export function ColorSelect(props: {onClose: () => void}) {
  const picking = signal(false);
  const collapsed = () => accent().system && systemAccent() >= 0;
  return (
    <>
      <Modal
        open
        width={560}
        title={tr('Custom color')}
        onClose={props.onClose}
        actions={
          <Button label={tr('OK')} variant="primary" onPress={props.onClose} />
        }
      >
        <Scroll style={{maxHeight: 460}}>
          <View style={{gap: space.md}}>
            <SettingRow icon="palette" title={tr('Palette style')}>
              <Picker
                label={tr('Palette style')}
                searchLabel={tr('Palette style')}
                icon="palette"
                items={ACCENT_STYLES.map(s => ({
                  value: s.id,
                  title: tr(s.name),
                }))}
                value={accent().variant}
                onChange={variant => useAccent({variant})}
              />
            </SettingRow>
            <SettingRow
              icon="monitorPlay"
              title={tr('Follow Windows accent color')}
              subtitle={
                systemAccent() >= 0
                  ? tr(
                      'Change it in Windows Settings › Personalization › Colors',
                    )
                  : tr("Couldn't read the system accent color")
              }
              disabled={systemAccent() < 0}
            >
              <OnOff
                label={tr('Follow Windows accent color')}
                checked={accent().system}
                disabled={systemAccent() < 0}
                onChange={system => useAccent({on: true, system})}
              />
            </SettingRow>
            <If when={!collapsed()}>
              <View
                style={{
                  flexDirection: 'row',
                  flexWrap: 'wrap',
                  justifyContent: 'center',
                  gap: space.lg,
                }}
              >
                <Swatch
                  rgb={shown(accent().custom)}
                  label={tr('Custom')}
                  selected={accent().on && accent().index < 0}
                  onPress={() => picking.set(true)}
                />
                <Each of={ACCENTS}>
                  {(choice, i) => (
                    <Swatch
                      rgb={shown(choice().rgb)}
                      label={tr(choice().name)}
                      selected={accent().on && accent().index === i()}
                      onPress={() =>
                        useAccent({on: true, system: false, index: i()})
                      }
                    />
                  )}
                </Each>
              </View>
            </If>
            <Text
              role="header"
              class="text-popover-foreground"
              style={{fontSize: type.body, fontWeight: '600'}}
            >
              {tr('Preview')}
            </Text>
            <Panel>
              <Text class="text-foreground" style={{fontSize: type.title}}>
                {tr('Title text')}
              </Text>
              <Text class="text-muted-foreground">{tr('Secondary text')}</Text>
              <View style={{flexDirection: 'row', gap: space.sm}}>
                <Button label={tr('Subscriptions')} variant="primary" />
                <Button label={tr('Favorites')} />
                <Button label={tr('Share')} variant="ghost" />
                <OnOff label={tr('Preview')} checked onChange={() => {}} />
              </View>
              <Meter value={0.6} />
            </Panel>
          </View>
        </Scroll>
      </Modal>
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
