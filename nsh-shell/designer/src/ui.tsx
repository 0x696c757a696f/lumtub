// The designer's own controls, in the page's theme (Mint), apart from the
// skin being drawn.
import {type JSX, signal, Text, View} from 'nsh';
import {Button, Collapsible} from 'nsh/base';
import {type IconName, icons} from '../../src/ui/icons';

/** A Phosphor icon of the app's icon font, in the colour of `class`. */
export function Glyph(props: {name: IconName; size?: number; class?: string}) {
  const size = () => props.size ?? 18;
  return (
    <Text
      accessible={false}
      allowFontScaling={false}
      class={props.class ?? 'text-foreground'}
      style={{
        fontFamily: 'Phosphor',
        fontSize: size(),
        lineHeight: size(),
        width: size(),
        height: size(),
        textAlign: 'center',
        pointerEvents: 'none',
      }}
    >
      {String.fromCodePoint(icons[props.name as keyof typeof icons])}
    </Text>
  );
}

/** A button with an icon and words; `compact` keeps only the icon, and the
 * words stay as its name for a screen reader and its tooltip. */
export function Action(props: {
  label: string;
  icon: IconName;
  main?: boolean;
  compact?: boolean;
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <Button
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`h-11 min-w-11 flex-row items-center justify-center gap-2 rounded-md px-3 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-ring ${
        props.main
          ? 'bg-primary hover:opacity-90 active:opacity-80'
          : 'border border-border hover:bg-accent active:bg-accent'
      }`}
    >
      <Glyph
        name={props.icon}
        class={props.main ? 'text-primary-foreground' : 'text-foreground'}
      />
      <If when={!props.compact}>
        <Text
          class={`text-sm font-medium ${
            props.main ? 'text-primary-foreground' : 'text-foreground'
          }`}
        >
          {props.label}
        </Text>
      </If>
    </Button>
  );
}

/** One choice of a few, side by side. */
export function Segments<T extends string>(props: {
  label: string;
  items: {id: T; label: string}[];
  value: T;
  disabled?: boolean;
  grow?: boolean;
  onChange: (id: T) => void;
}) {
  return (
    <View
      role="radiogroup"
      accessibilityLabel={props.label}
      class={`flex-row rounded-md border border-border p-0.5 ${
        props.grow ? 'self-stretch' : ''
      } ${props.disabled ? 'opacity-40' : ''}`}
    >
      <Each of={props.items}>
        {item => (
          <Button
            role="radio"
            selected={props.value === item().id}
            disabled={props.disabled}
            accessibilityLabel={item().label}
            onPress={() => props.onChange(item().id)}
            class={`h-10 items-center justify-center rounded px-3 focus-visible:outline-2 focus-visible:outline-ring ${
              props.grow ? 'flex-1' : ''
            } ${
              props.value === item().id
                ? 'bg-selected'
                : 'hover:bg-accent active:bg-accent'
            }`}
          >
            <Text
              class={`text-sm ${
                props.value === item().id
                  ? 'font-semibold text-selected-foreground'
                  : 'text-muted-foreground'
              }`}
            >
              {item().label}
            </Text>
          </Button>
        )}
      </Each>
    </View>
  );
}

/** A group of fields under a heading that folds. */
export function Section(props: {
  title: string;
  open?: boolean;
  children?: JSX.Element;
}) {
  const open = signal(props.open ?? false);
  return (
    <View class="mt-2 rounded-lg border border-border">
      <Collapsible
        open={open()}
        content={<View class="px-3 pb-3">{props.children}</View>}
      >
        <Button
          expanded={open()}
          accessibilityLabel={props.title}
          onPress={() => open.set(!open())}
          class="h-11 flex-row items-center justify-between rounded-lg px-3 hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
        >
          <Text class="text-sm font-semibold text-foreground">{props.title}</Text>
          <Glyph
            name={open() ? 'caretUp' : 'caretDown'}
            size={16}
            class="text-muted-foreground"
          />
        </Button>
      </Collapsible>
    </View>
  );
}

/** The calls `settled` still holds back. */
const waiting = new Set<() => void>();

/** Runs what `settled` holds back, at once: before what it was made for is
 * left (another skin, the other side) or read (saving). */
export function flush(): void {
  for (const run of [...waiting]) run();
}

/** Runs the last of a burst of calls, `wait` ms after it: one skin rewrite
 * for a drag or a run of key presses, not one per event. */
export function settled<T>(wait: number, run: (value: T) => void): (value: T) => void {
  let timer = 0;
  let last: T;
  const now = () => {
    clearTimeout(timer);
    // Already run by `flush`, as a timer of an earlier call may find it.
    if (waiting.delete(now)) run(last);
  };
  return value => {
    last = value;
    waiting.add(now);
    clearTimeout(timer);
    timer = setTimeout(now, wait);
  };
}
