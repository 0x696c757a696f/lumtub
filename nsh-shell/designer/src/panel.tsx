// The side panel: which skin to start from, its fields (Design) or its
// text (skin.jsonc), and what the check says of it.
import {effect, Scroll, signal, Text, View} from 'nsh';
import {
  Button,
  ColorArea,
  ColorField,
  ColorPicker,
  ColorSlider,
  Editor,
  Input,
  Popover,
  Select,
  Slider,
  Switch,
  Tab,
  Tabs,
} from 'nsh/base';
import {type DesignRow, Skins} from 'lumtub-designer';
import {
  builtIn,
  dark,
  edit,
  facts,
  openBuiltIn,
  problem,
  rows,
  show,
  source,
  warnings,
} from './state';
import {Glyph, Section, Segments, settled} from './ui';

/** How long typing or dragging rests before the skin is rewritten. */
const REST = 350;
const DRAG = 60;

const BUILT_IN = Skins.builtIn();
const SECTIONS = ['Colours', 'Shape', 'Window', 'Controls', 'Cards'];
const THUMB = 'size-4 rounded-full border-2 border-white';

function StartFrom() {
  const items = BUILT_IN.map(skin => ({value: skin.id, title: skin.name}));
  const title = () =>
    BUILT_IN.find(skin => skin.id === builtIn())?.name ??
    (facts()?.name || 'Your skin');
  return (
    <View class="gap-1">
      <Text class="text-xs text-muted-foreground">Start from</Text>
      <Select
        items={items}
        value={builtIn() || null}
        onChange={({value}) => {
          if (value) void openBuiltIn(value);
        }}
        accessibilityLabel="Start from"
        offset={4}
        popupClass="max-h-96 rounded-lg border border-border bg-popover p-1 shadow-md"
        itemClass="h-10 justify-center rounded-md px-3 text-sm text-popover-foreground focus:bg-accent"
        trigger={
          <View class="h-11 flex-row items-center justify-between rounded-md border border-input px-3 hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring">
            <Text class="text-sm text-foreground">{title()}</Text>
            <Glyph name="caretDown" size={16} class="text-muted-foreground" />
          </View>
        }
      />
      <Text class="text-xs text-muted-foreground">
        Or open your own skin above, or drop skin.jsonc with its pictures and
        fonts here.
      </Text>
    </View>
  );
}

function TextRow(props: {label: string; field: string; value: string}) {
  const text = signal(props.value);
  let sent = props.value;
  // Another skin, or the file's text, changed it: show that. What the
  // visitor typed and this row sent is already shown.
  effect(() => {
    if (props.value !== sent) {
      sent = props.value;
      text.set(props.value);
    }
  });
  const typed = settled<string>(REST, value => {
    sent = value;
    edit(() => Skins.described(props.field, value));
  });
  return (
    <View class="mt-2 gap-1">
      <Text class="text-xs text-muted-foreground">{props.label}</Text>
      <Input
        value={text()}
        accessibilityLabel={props.label}
        onChange={({value}) => {
          text.set(value);
          typed(value);
        }}
        class="h-11 rounded-md border border-input px-3 text-sm text-foreground focus-visible:outline-2 focus-visible:outline-ring"
      />
    </View>
  );
}

function ColorRow(props: {row: DesignRow}) {
  const picked = signal(props.row.color || '#808080');
  let sent = props.row.color;
  effect(() => {
    if (props.row.color !== sent) {
      sent = props.row.color;
      picked.set(props.row.color || '#808080');
    }
  });
  const chosen = settled<string>(DRAG, color => {
    sent = color;
    edit(() => Skins.withColor(props.row.index, color, dark()));
  });
  const said = () =>
    props.row.rich
      ? 'gradient or picture'
      : props.row.color || 'as Lumtub draws it';
  return (
    <View class="min-h-11 flex-row items-center gap-1">
      <Popover
        class="flex-1"
        offset={6}
        margin={8}
        popupClass="w-64 gap-3 rounded-lg border border-border bg-popover p-3 shadow-lg"
        trigger={
          <Button
            accessibilityLabel={`${props.row.label}: ${said()}`}
            class="min-h-11 flex-row items-center gap-3 rounded-md px-1 hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
          >
            <View
              class="size-7 items-center justify-center rounded-md border border-border"
              style={{backgroundColor: props.row.color || undefined}}
            >
              <If when={!props.row.color}>
                <Glyph name="minus" size={14} class="text-muted-foreground" />
              </If>
            </View>
            <Text class="flex-1 text-sm text-foreground">{props.row.label}</Text>
            <Text class="text-xs text-muted-foreground">{said()}</Text>
          </Button>
        }
      >
        <Text class="text-sm font-semibold text-popover-foreground">
          {props.row.label}
        </Text>
        <ColorPicker
          value={picked()}
          format="hex"
          onChange={({formatted}) => {
            picked.set(formatted);
            chosen(formatted);
          }}
          class="gap-3"
        >
          <ColorArea
            accessibilityLabel="Saturation and brightness"
            class="h-36"
            panelClass="rounded-md"
            thumbClass={THUMB}
            fillThumb
          />
          <ColorSlider
            colorSpace="hsb"
            channel="hue"
            accessibilityLabel="Hue"
            class="h-6 justify-center px-2"
            trackClass="h-2.5 rounded-full"
            thumbClass={THUMB}
            fillThumb
          />
          <ColorSlider
            colorSpace="hsb"
            channel="alpha"
            accessibilityLabel="Opacity"
            class="h-6 justify-center px-2"
            trackClass="h-2.5 rounded-full"
            thumbClass={THUMB}
            fillThumb
          />
          <ColorField
            accessibilityLabel="Colour as hex"
            class="h-10 rounded-md border border-input px-3 text-sm text-popover-foreground"
          />
        </ColorPicker>
      </Popover>
      <If when={props.row.color}>
        <Button
          accessibilityLabel={`Leave ${props.row.label} to Lumtub`}
          onPress={() => edit(() => Skins.without(props.row.index, dark()))}
          class="size-11 items-center justify-center rounded-md hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
        >
          <Glyph name="x" size={14} class="text-muted-foreground" />
        </Button>
      </If>
    </View>
  );
}

function NumberRow(props: {row: DesignRow}) {
  const fine = () => props.row.max <= 1;
  const shown = signal(props.row.number);
  let sent = props.row.number;
  effect(() => {
    if (props.row.number !== sent) {
      sent = props.row.number;
      shown.set(props.row.number);
    }
  });
  const moved = settled<number>(DRAG, value => {
    sent = value;
    edit(() => Skins.withNumber(props.row.index, value, dark()));
  });
  return (
    <View class="min-h-11 flex-row items-center gap-2">
      <Text class="flex-1 text-sm text-foreground">{props.row.label}</Text>
      <Slider
        value={shown()}
        min={props.row.min}
        max={props.row.max}
        step={fine() ? 0.01 : 1}
        accessibilityLabel={props.row.label}
        onChange={({value}) => {
          shown.set(value as number);
          moved(value as number);
        }}
        class="h-11 w-36 justify-center"
        trackClass="h-1.5 rounded-full bg-muted"
        rangeClass="rounded-full bg-primary"
        thumbClass="size-4 rounded-full bg-primary focus-visible:outline-2 focus-visible:outline-ring"
      />
      <Text class="w-9 text-right text-xs text-muted-foreground">
        {fine() ? shown().toFixed(2) : String(Math.round(shown()))}
      </Text>
    </View>
  );
}

function SwitchRow(props: {row: DesignRow}) {
  return (
    <Switch
      checked={props.row.on}
      onChange={({checked}) =>
        edit(() => Skins.withSwitch(props.row.index, checked, dark()))
      }
      accessibilityLabel={props.row.label}
      class="min-h-11 flex-row items-center justify-between gap-3"
      trackClass="w-10 rounded-full bg-switch-off p-0.5 checked:bg-primary"
      thumbClass="size-5 rounded-full bg-background shadow-sm checked:translate-x-4"
    >
      <Text class="flex-1 text-sm text-foreground">{props.row.label}</Text>
    </Switch>
  );
}

function Row(props: {row: DesignRow}) {
  return (
    <If
      when={props.row.kind === 'color'}
      else={
        <If
          when={props.row.kind === 'number'}
          else={<SwitchRow row={props.row} />}
        >
          <NumberRow row={props.row} />
        </If>
      }
    >
      <ColorRow row={props.row} />
    </If>
  );
}

function Design() {
  const sides = () => facts()?.sides ?? 'light';
  return (
    <Scroll class="flex-1">
      <View class="pb-4 pr-1">
        <If when={sides() === 'both'}>
          <Text class="text-xs text-muted-foreground">
            {dark()
              ? 'Editing the dark side (overrides.dark). Turn Dark off to edit the light side.'
              : 'Editing the light side. Turn Dark on to edit the dark side.'}
          </Text>
        </If>
        <Section title="Skin" open>
          <TextRow label="Name" field="name" value={facts()?.name ?? ''} />
          <TextRow
            label="Description"
            field="description"
            value={facts()?.description ?? ''}
          />
          <View class="mt-3">
            <Segments
              label="Sides"
              grow
              items={[
                {id: 'light', label: 'Light'},
                {id: 'dark', label: 'Dark'},
                {id: 'both', label: 'Both'},
              ]}
              value={sides()}
              onChange={id =>
                edit(() =>
                  Skins.described('brightness', id === 'both' ? 'auto' : id),
                )
              }
            />
          </View>
        </Section>
        <Each of={SECTIONS}>
          {section => (
            <Section title={section()} open={section() === 'Colours'}>
              <Each
                of={rows().filter(row => row.section === section())}
                key={row => row.index}
              >
                {row => <Row row={row()} />}
              </Each>
            </Section>
          )}
        </Each>
      </View>
    </Scroll>
  );
}

function File() {
  const typed = settled<string>(REST, show);
  return (
    <View class="flex-1 gap-1">
      <Editor
        value={source()}
        onChange={({value}) => typed(value)}
        language="json"
        accessibilityLabel="skin.jsonc"
        fontSize={12}
        class="flex-1 rounded-md border border-input"
      />
      <Text class="text-xs text-muted-foreground">
        Changes made in Design rewrite the file without its comments.
      </Text>
    </View>
  );
}

function Check() {
  const lines = () => [
    ...warnings(),
    ...(facts()?.missing ?? []).map(
      name => `${name} is named by the skin and not here: open it with the skin.`,
    ),
  ];
  const passed = () => problem() === '' && lines().length === 0;
  return (
    <View
      class={`mt-3 rounded-lg border p-3 ${
        passed() ? 'border-border' : 'border-danger-wash-foreground'
      }`}
    >
      <View class="flex-row items-center gap-2" accessibilityLiveRegion="polite">
        <Glyph
          name={passed() ? 'checkCircle' : 'warningCircle'}
          size={20}
          class={passed() ? 'text-primary' : 'text-danger-wash-foreground'}
        />
        <Text class="flex-1 text-sm font-semibold text-foreground">
          {problem() !== ''
            ? 'The file cannot be read'
            : passed()
              ? 'The skin passes the check'
              : `${lines().length} warning${lines().length === 1 ? '' : 's'} to fix`}
        </Text>
      </View>
      <If when={!passed()}>
        <Scroll class="mt-2 max-h-32">
          <If when={problem() !== ''}>
            <Text class="text-xs text-foreground">
              {problem()}
            </Text>
          </If>
          <Each of={lines()}>
            {line => (
              <Text class="mb-1 text-xs text-foreground">
                {`• ${line()}`}
              </Text>
            )}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}

export function Panel() {
  const tab = signal<'design' | 'file'>('design');
  const item = (value: 'design' | 'file', label: string) => (
    <Tab
      selected={tab() === value}
      onPress={() => tab.set(value)}
      class="group h-10 flex-1 items-center justify-center rounded px-3"
    >
      <Text class="text-sm text-muted-foreground group-selected:font-semibold group-selected:text-foreground">
        {label}
      </Text>
    </Tab>
  );
  return (
    <View class="flex-1 p-4">
      <StartFrom />
      <Text class="mt-2 text-xs text-muted-foreground">
        Drawn by Lumtub 0.3 (NSH), with the app's own code. Lumtub 0.2
        (Flutter) reads the same file.
      </Text>
      <Tabs
        class="mt-3 flex-row rounded-md border border-border p-0.5"
        indicatorClass="inset-y-0.5 rounded bg-selected"
      >
        {item('design', 'Design')}
        {item('file', 'skin.jsonc')}
      </Tabs>
      <View class="mt-3 flex-1">
        <If when={tab() === 'design'} else={<File />}>
          <Design />
        </If>
      </View>
      <Check />
    </View>
  );
}
