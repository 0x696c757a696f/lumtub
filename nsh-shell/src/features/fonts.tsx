// Settings › App font (lib/ui/pages/settings_subpages.dart `_FontPage`): the
// fonts offered, those installed on the computer, the text's size, and what
// both look like.
import {computed, signal, Text, View} from 'nsh';
import {font, offeredFonts, useFont} from '../app/appearance';
import {tr} from '../app/l10n';
import {TEXT_SCALES, textScale, useTextScale} from '../app/looks';
import {
  fontsRead,
  installedFonts,
  loadInstalledFonts,
} from '../app/system-fonts';
import {Button, RadioMark, SearchField, space, type, ValueSlider} from '../ui';
import {type Entry, headerEntry, LongRows, tipEntry} from './setting-section';
import {PlainRow} from './setting-tiles';

/** One font, its name drawn in it. */
function FontChoice(props: {value: string; title: string; family?: string}) {
  const on = () => font() === props.value;
  return (
    <PlainRow
      faint
      role="radio"
      checked={on()}
      leading={
        <View style={{paddingHorizontal: 10}}>
          <RadioMark on={on()} />
        </View>
      }
      title={props.title}
      face={props.family}
      subtitle={props.family === props.title ? undefined : props.family}
      onPress={() => useFont(props.value)}
    />
  );
}

/** Words under a row's padding, for a list with nothing to show. */
function NothingFound() {
  return (
    <Text
      class="text-muted-foreground"
      style={{fontSize: type.body, lineHeight: 20, padding: space.lg}}
    >
      {tr('No installed fonts match')}
    </Text>
  );
}

function SizeRow() {
  const percent = () => Math.round(textScale() * 100);
  const move = (value: number) => useTextScale(value / 100);
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        minHeight: 56,
        paddingHorizontal: space.lg,
      }}
    >
      <ValueSlider
        label={tr('Font size')}
        value={percent()}
        min={TEXT_SCALES[0]! * 100}
        max={TEXT_SCALES.at(-1)! * 100}
        step={5}
        onChange={move}
        onChangeEnd={move}
      />
      <Text
        class="text-foreground"
        style={{width: 48, fontSize: type.body, lineHeight: 20}}
      >
        {`${percent()}%`}
      </Text>
      <FontReset />
    </View>
  );
}

function FontReset() {
  return (
    <Button
      label={tr('Reset')}
      variant="ghost"
      onPress={() => {
        useFont('auto');
        useTextScale(1);
      }}
    />
  );
}

function Preview() {
  return (
    <View
      style={{
        gap: space.xs,
        paddingHorizontal: space.lg,
        paddingVertical: space.md,
      }}
    >
      <Text
        class="text-foreground"
        style={{fontSize: type.titleLarge, lineHeight: 28}}
      >
        {tr('Lumtub makes YouTube better on Windows')}
      </Text>
      <Text
        class="text-foreground"
        style={{fontSize: type.body, lineHeight: 20}}
      >
        {tr('The quick brown fox jumps over the lazy dog. 0123456789')}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.caption, lineHeight: 16, fontWeight: '500'}}
      >
        {tr('Channel name · 120K views · 3 days ago')}
      </Text>
    </View>
  );
}

const fontEntry = (value: string, title: string, family?: string): Entry => ({
  title,
  id: value,
  row: () => <FontChoice value={value} title={title} family={family} />,
});

export function FontPage() {
  loadInstalledFonts();
  const query = signal('');
  const offered = offeredFonts().map(({value, title}) =>
    fontEntry(
      value,
      title,
      value === 'auto' || value === 'system' ? undefined : value,
    ),
  );
  const taken = new Set(offered.map(entry => entry.id));
  const installed = computed(() =>
    installedFonts()
      .filter(name => !taken.has(name))
      .map(name => ({
        lower: name.toLowerCase(),
        entry: fontEntry(name, name, name),
      })),
  );
  const found = computed(() => {
    const text = query().trim().toLowerCase();
    return installed()
      .filter(name => name.lower.includes(text))
      .map(name => name.entry);
  });
  const head: Entry[] = [
    headerEntry(tr('Font')),
    ...offered,
    headerEntry(tr('Installed system fonts')),
    {
      title: '',
      id: 'search',
      row: () => (
        <View style={{paddingHorizontal: space.lg, paddingVertical: space.sm}}>
          <SearchField
            value={query()}
            placeholder={tr('Search installed fonts')}
            iconSize={18}
            onChange={text => query.set(text)}
            onSubmit={() => {}}
          />
        </View>
      ),
    },
  ];
  const none: Entry = {title: '', id: 'none', row: () => <NothingFound />};
  const tail: Entry[] = [
    headerEntry(tr('Font size')),
    {title: tr('Font size'), row: () => <SizeRow />},
    headerEntry(tr('Preview')),
    {title: tr('Preview'), row: () => <Preview />},
    tipEntry(() =>
      tr(
        "Noto Sans CJK SC is bundled with Lumtub. System fonts are read from the current Windows user's font collection.",
      ),
    ),
  ];
  return (
    <LongRows
      entries={[
        ...head,
        ...found(),
        ...(found().length === 0 && fontsRead() ? [none] : []),
        ...tail,
      ]}
    />
  );
}
