// The rows of the settings (lib/widgets/settings_tiles.dart).
import {type JSX, List, signal, Text, View, windowSize} from 'nsh';
import {PHONE_BELOW} from '../app/form';
import {rtl, tr} from '../app/l10n';
import {tv, tvStop} from '../app/tv';
import {
  Button,
  compact,
  dismiss,
  Icon,
  type IconName,
  Modal,
  OnOff,
  PickMenu,
  type PickerItem,
  Pressable,
  RadioMark,
  smoothWheel,
  space,
  STATE_LAYER,
  TickBox,
  type,
  ValueSlider,
} from '../ui';
import {createRipple} from '../ui/Ripple';
import {valueBeside} from './setting-section';
import {type Slide, SlideDialog, slideItems} from './slide-setting';

/** The least height of a row: enough for a finger (48) and for a remote's
 * focus (56), and a point for the hairline of the row after it. */
const ROW_HEIGHT = 57;

/** How the icon, the value and the control of a row that is off are drawn. */
const OFF = 0.38;

/** A dialog of more choices than this makes only the ones in sight. */
const LISTED = 20;

/** The side of the patch a group's icon stands on in a phone's list. */
const PATCH = 36;
/** Where the names start beside such icons: the row's padding, the patch
 * and the gap after it. */
export const PATCH_INSET = space.lg + PATCH + space.lg;

/** A group's icon on a small patch tinted with the skin's accent, as the
 * groups show on a phone (`_IconPatch`). */
export function IconPatch(props: {icon: IconName}) {
  return (
    <View
      class="bg-primary-wash"
      style={{
        width: PATCH,
        height: PATCH,
        borderRadius: PATCH / 3,
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <Icon name={props.icon} size={20} tone="primary-wash-foreground" />
    </View>
  );
}

/** The room such a list has. */
const LONG_LIST = {width: 420, maxWidth: '100%', height: 420} as const;

/** The dialog that picks one of [items] (`SelectDialog`): a press takes it
 * and closes. */
export function SelectDialog(props: {
  title: string;
  items: PickerItem[];
  value: string;
  onChange: (value: string) => void;
  /** A choice that is told when picked while already chosen. */
  again?: string;
  /** What stands under the choices, given what closes the dialog first. */
  below?: Below;
  onDone: () => void;
}) {
  const take = (value: string) =>
    dismiss(() => {
      const {value: before, again, onChange, onDone} = props;
      onDone();
      if (value !== before || value === again) onChange(value);
    });
  const row = (item: () => PickerItem) => {
    const on = () => item().value === props.value;
    return (
      <Pressable
        look="band"
        role="radio"
        accessibilityLabel={item().title}
        accessibilityState={{checked: on()}}
        onPress={() => take(item().value)}
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.xl + 2,
          minHeight: 48,
          paddingVertical: space.sm,
          paddingStart: space.xl + 2,
          paddingEnd: space.xl,
        }}
      >
        <RadioMark on={on()} />
        <View style={{flex: 1}}>
          <Text
            class="text-foreground"
            style={{fontSize: type.title, lineHeight: 24, fontWeight: '500'}}
          >
            {item().title}
          </Text>
          <If when={item().detail}>
            {detail => (
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption, lineHeight: 17}}
              >
                {detail()}
              </Text>
            )}
          </If>
        </View>
      </Pressable>
    );
  };
  return (
    <Modal open rows title={props.title} onClose={props.onDone}>
      <If
        when={props.items.length > LISTED}
        else={
          <View role="radiogroup" accessibilityLabel={props.title}>
            <Each of={props.items} key={item => item.value}>
              {row}
            </Each>
          </View>
        }
      >
        <List
          smoothWheel={smoothWheel()}
          each={props.items}
          keyExtractor={item => item.value}
          estimatedItemSize={48}
          style={LONG_LIST}
        >
          {row}
        </List>
      </If>
      {props.below?.(then => dismiss(() => (props.onDone(), then())))}
    </Modal>
  );
}

/** More under a dialog's choices: a note, or rows that close it first. */
export type Below = (after: (then: () => void) => void) => JSX.Element;

/** A line of explanation under a dialog's choices. */
export function DialogNote(props: {text: string}) {
  return (
    <Text
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        lineHeight: 17,
        paddingTop: space.sm,
        paddingHorizontal: space.xl,
      }}
    >
      {props.text}
    </Text>
  );
}

/** A setting's row (`NormalItem`): its icon, name and current value or
 * help, and its control at the end; with [onPress], the whole row is a
 * button. */
export function SettingRow(props: {
  icon: IconName;
  /** Its icon filled. */
  fill?: boolean;
  leading?: JSX.Element;
  title: string;
  subtitle?: string;
  disabled?: boolean;
  onPress?: () => void;
  /** Its name in the colour of its help: what it opens is off. */
  quiet?: boolean;
  /** It is one of a list of pages (a phone's groups). */
  tab?: boolean;
  /** The row is a switch, on or off: said so to a screen reader. */
  switched?: boolean;
  /** It opens a page: the mark of one stands at its end. */
  opens?: boolean;
  /** A choice among [items]. A row whose subtitle tells the choice opens
   * them in a dialog (`pickFromDialog`); one without shows it, at its end
   * where the row is wide enough and under its name where it is not, and
   * opens them as a menu there (`PopupItem`), as every row of a TV does. */
  pick?: {
    items: PickerItem[];
    value: string;
    onChange: (value: string) => void;
    label?: string;
    below?: Below;
    /** A choice with its own editor: picked again, it opens that. */
    again?: string;
  };
  /** A number on a scale: the row opens a slider, on a TV a list. */
  slide?: Slide;
  children?: JSX.Element;
}) {
  const open = signal(false);
  const height = signal(0);
  const pick = () =>
    props.slide && tv()
      ? {
          items: slideItems(props.slide),
          value: String(props.slide.value),
          onChange: (v: string) => props.slide?.onChange(Number(v)),
          label: props.slide.label,
        }
      : props.pick;
  // A menu says nothing of the choice made already, so a TV shows the
  // dialog while the one with an editor is chosen.
  const asks = () =>
    (!tv() || (!!props.pick && props.pick.value === props.pick.again)) &&
    (props.slide ? true : !!props.pick && props.subtitle !== undefined);
  const menu = () => (asks() ? undefined : pick());
  const press = () => (asks() ? () => open.set(true) : props.onPress);
  // A phone's row puts what does not fit beside the name under it.
  const narrow = () => windowSize().width < PHONE_BELOW;
  const chosen = () =>
    menu()?.items.find(item => item.value === menu()?.value)?.title ?? '';
  const wide = valueBeside();
  const beside = () => !!menu() && props.subtitle === undefined && wide();
  const subtitle = () => props.subtitle ?? (beside() ? '' : chosen());
  // A TV's row keeps its description to one line until the remote is on
  // it, so a page of rows is not a page of paragraphs (docs/TV.md,
  // settings).
  let remoteOn: () => boolean = () => false;
  // A TV's remote stops on the row of a choice as on every other row.
  const stop = pick() && tv() ? tvStop({off: () => props.disabled}) : null;
  const brief = () =>
    tv() && !!(press() || pick()) && !remoteOn() && !stop?.focused();
  const style = () =>
    ({
      flexDirection: 'row',
      flexWrap: narrow() ? 'wrap' : 'nowrap',
      alignItems: 'center',
      gap: space.lg,
      paddingStart: space.lg,
      paddingEnd: space.xl,
      paddingTop: compact() ? space.sm : space.md,
      paddingBottom: (compact() ? space.sm : space.md) + 1,
      minHeight: ROW_HEIGHT - (compact() ? space.sm : 0),
    }) as const;
  const faded = () => (props.disabled ? OFF : 1);
  const body = () => (
    <>
      <View style={{opacity: faded()}}>
        {props.leading ?? (
          <Icon
            name={props.icon}
            fill={props.fill}
            size={24}
            tone="muted-foreground"
          />
        )}
      </View>
      <View style={{flex: 1, minWidth: narrow() ? 120 : undefined}}>
        <Text
          class={props.quiet ? 'text-muted-foreground' : 'text-foreground'}
          style={{fontSize: type.title, lineHeight: 24, fontWeight: '500'}}
        >
          {props.title}
        </Text>
        <If when={subtitle().length > 0}>
          <Text
            class="text-muted-foreground"
            style={{
              fontSize: type.caption,
              lineHeight: 17,
              numberOfLines: brief() ? 1 : undefined,
            }}
          >
            {brief() ? subtitle().split('\n', 1)[0] : subtitle()}
          </Text>
        </If>
      </View>
      {props.children}
      <If when={menu()}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: 6,
            maxWidth: '45%',
            opacity: faded(),
          }}
        >
          <If when={beside()}>
            <Text
              class="text-muted-foreground"
              style={{
                flexShrink: 1,
                fontSize: type.body,
                lineHeight: 20,
                textAlign: 'end',
                numberOfLines: 2,
              }}
            >
              {chosen()}
            </Text>
          </If>
          <Icon name="caretDown" size={14} tone="muted-foreground" />
        </View>
      </If>
      <If when={props.opens}>
        <Icon
          name={rtl() ? 'caretLeft' : 'caretRight'}
          size={16}
          tone="muted-foreground"
        />
      </If>
    </>
  );
  const ripple = createRipple();
  const look = `${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring ${stop ? 'focus:bg-foreground/20' : ''}`;
  return (
    <>
      <If
        when={menu()}
        else={
          <If when={press()} else={<View style={style()}>{body()}</View>}>
            {onPress => (
              <Pressable
                look="band"
                role={
                  props.tab
                    ? 'tab'
                    : props.switched === undefined
                      ? undefined
                      : 'switch'
                }
                accessibilityLabel={
                  props.slide?.label ?? props.pick?.label ?? props.title
                }
                accessibilityState={
                  props.switched === undefined
                    ? undefined
                    : {checked: props.switched}
                }
                disabled={props.disabled}
                remote={on => (remoteOn = on)}
                onPress={onPress()}
                style={style()}
              >
                {body()}
              </Pressable>
            )}
          </If>
        }
      >
        {picked => (
          <PickMenu
            label={picked().label ?? props.title}
            searchLabel={tr('Search')}
            items={picked().items}
            value={picked().value}
            disabled={props.disabled}
            onChange={picked().onChange}
            atEnd={beside()}
            over={height()}
          >
            <View
              {...stop?.props}
              class={ripple.classes(look)}
              onPressDown={ripple.down}
              onPressUp={ripple.up}
              onLayout={e => {
                ripple.measure(e);
                height.set(e.bounds.size.height);
              }}
              style={style()}
            >
              {ripple.layer(() => look)}
              {body()}
            </View>
          </PickMenu>
        )}
      </If>
      <If when={open() ? props.slide : undefined}>
        {slide => (
          <SlideDialog
            title={props.title}
            slide={slide()}
            onDone={() => open.set(false)}
          />
        )}
      </If>
      <If when={open() && !props.slide ? props.pick : undefined}>
        {picked => (
          <SelectDialog
            title={props.title}
            items={picked().items}
            value={picked().value}
            onChange={picked().onChange}
            again={picked().again}
            below={picked().below}
            onDone={() => open.set(false)}
          />
        )}
      </If>
    </>
  );
}

/** A row that turns something on or off (`SwitchItem`). */
export function SwitchRow(props: {
  icon: IconName;
  fill?: boolean;
  leading?: JSX.Element;
  title: string;
  subtitle?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  // The whole row turns it, one stop for a screen reader and a remote; the
  // switch in it is drawn and takes its own presses.
  return (
    <SettingRow
      icon={props.icon}
      fill={props.fill}
      leading={props.leading}
      title={props.title}
      subtitle={props.subtitle}
      disabled={props.disabled}
      switched={props.checked}
      onPress={() => props.onChange(!props.checked)}
    >
      <View importantForAccessibility="no-hide-descendants" style={SWITCH}>
        <OnOff
          inRow
          small
          label={props.title}
          checked={props.checked}
          disabled={props.disabled}
          onChange={props.onChange}
        />
      </View>
    </SettingRow>
  );
}

/** The place of a row's switch (`Transform.scale` keeps Material's). */
const SWITCH = {
  width: 60,
  height: 24,
  paddingEnd: 3,
  justifyContent: 'center',
  alignItems: 'flex-end',
} as const;

/** A row that opens more, with a switch of its own beside it, apart by a
 * line; its name is quiet while that is off (`SwitchItem` with `onTap`). */
export function SplitSwitchRow(props: {
  icon: IconName;
  title: string;
  subtitle: string;
  checked: boolean;
  onChange: (on: boolean) => void;
  onPress: () => void;
}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center'}}>
      <View style={{flex: 1}}>
        <SettingRow
          icon={props.icon}
          title={props.title}
          subtitle={props.subtitle}
          quiet={!props.checked}
          onPress={props.onPress}
        />
      </View>
      <View class="bg-muted-foreground/30" style={{width: 1, height: 25}} />
      <View style={{paddingStart: space.xs, paddingEnd: space.lg}}>
        <View style={SWITCH}>
          <OnOff
            small
            label={props.title}
            checked={props.checked}
            onChange={props.onChange}
          />
        </View>
      </View>
    </View>
  );
}

/** What a row has to say with nothing to press, as quiet words beside its
 * icon, under a [title] where it has one. */
export function FactRow(props: {icon: IconName; title?: string; text: string}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        paddingStart: space.lg,
        paddingEnd: space.xl,
        paddingTop: space.md,
        paddingBottom: space.md + 1,
        minHeight: ROW_HEIGHT,
      }}
    >
      <Icon name={props.icon} size={24} tone="muted-foreground" />
      <View style={{flex: 1}}>
        <If when={props.title}>
          <Text class="text-foreground" style={{fontSize: 13, lineHeight: 20}}>
            {props.title}
          </Text>
        </If>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 18}}
        >
          {props.text}
        </Text>
      </View>
    </View>
  );
}

/** How a plain row draws its name and the words under it, the least height
 * it has with one and with both, and the room over and under them: a row of a section,
 * one of a long list (`dense`), and outside a section one with Material's
 * own height (`loose`) and the heading of what folds away under it. */
const PLAIN = {
  row: {
    name: [type.title, 24],
    words: [type.body, 20],
    one: 56,
    both: 56,
    pad: 12,
  },
  dense: {
    name: [13, 20],
    words: [type.caption, 17],
    one: 48,
    both: 56,
    pad: 12,
  },
  loose: {
    name: [type.title, 24],
    words: [type.body, 20],
    one: 56,
    both: 72,
    pad: 8,
  },
  heading: {
    name: [type.body, 20],
    words: [type.caption, 17],
    one: 56,
    both: 72,
    pad: 8,
  },
} as const;

/** The room at the sides of a plain row, and over and under it. */
interface RowPad {
  start: number;
  end: number;
  y: number;
}

/** A row that is no setting: a sign-in, a server, a channel (Material's
 * `ListTile`). With [onPress] all of it is a button. */
export function PlainRow(props: {
  look?: keyof typeof PLAIN;
  leading?: JSX.Element;
  title: string;
  /** The font its name is drawn in, where not the app's. */
  face?: string;
  subtitle?: string;
  /** The words under its name are small (`_faint`). */
  faint?: boolean;
  /** At most so many lines of them. */
  lines?: number;
  /** The words under its name can be selected and copied. */
  selectable?: boolean;
  /** A control in the place of the words under its name. */
  under?: JSX.Element;
  /** Its icon and control stand beside its name, not in its middle
   * (`isThreeLine`). */
  top?: boolean;
  /** The room round it (`contentPadding`), over its look's own; then it
   * stands alone, with no hairline after it. */
  pad?: RowPad;
  disabled?: boolean;
  role?: 'button' | 'switch' | 'radio' | 'checkbox';
  /** A switch or a choice, on or off. */
  checked?: boolean;
  /** It shows and hides what is under it. */
  expanded?: boolean;
  onPress?: () => void;
  children?: JSX.Element;
}) {
  const look = () => PLAIN[props.look ?? 'row'];
  const words = () => (props.faint ? PLAIN.dense.words : look().words);
  const hairline = () => (props.pad ? 0 : 1);
  const style = () =>
    ({
      flexDirection: 'row',
      alignItems: props.top ? 'flex-start' : 'center',
      gap: space.lg,
      minHeight: (props.subtitle ? look().both : look().one) + hairline(),
      paddingTop: props.pad?.y ?? look().pad,
      paddingBottom: (props.pad?.y ?? look().pad) + hairline(),
      paddingStart: props.pad?.start ?? space.lg,
      paddingEnd: props.pad?.end ?? space.xl,
    }) as const;
  const faded = () => (props.disabled ? OFF : 1);
  const body = () => (
    <>
      <If when={props.leading}>
        <View style={{opacity: faded()}}>{props.leading}</View>
      </If>
      <View style={{flex: 1}}>
        <Text
          class="text-foreground"
          style={{
            fontSize: look().name[0],
            lineHeight: look().name[1],
            fontWeight: props.look === 'heading' ? '600' : undefined,
            fontFamily: props.face,
            opacity: faded(),
          }}
        >
          {props.title}
        </Text>
        <If when={props.subtitle}>
          <Text
            class={`text-muted-foreground ${props.selectable ? 'select-text' : ''}`}
            style={{
              fontSize: words()[0],
              lineHeight: words()[1],
              numberOfLines: props.lines,
            }}
          >
            {props.subtitle}
          </Text>
        </If>
        {props.under}
      </View>
      <If when={props.expanded !== undefined}>
        <Icon
          name={props.expanded ? 'caretUp' : 'caretDown'}
          size={20}
          tone={props.expanded ? 'primary' : 'muted-foreground'}
        />
      </If>
      {props.children}
    </>
  );
  return (
    <If when={props.onPress} else={<View style={style()}>{body()}</View>}>
      {onPress => (
        <Pressable
          look={props.pad ? 'row' : 'band'}
          role={props.role ?? 'button'}
          accessibilityLabel={props.title}
          accessibilityState={{
            checked: props.checked,
            expanded: props.expanded,
          }}
          disabled={props.disabled}
          onPress={onPress()}
          style={style()}
        >
          {body()}
        </Pressable>
      )}
    </If>
  );
}

/** A number on a scale with its slider under the row's name (a `ListTile`
 * with a `Slider`); a TV's row opens a list. */
export function SlideRow(props: {icon: IconName; title: string; slide: Slide}) {
  return (
    <If
      when={tv()}
      else={
        <PlainRow
          leading={<Icon name={props.icon} size={24} tone="muted-foreground" />}
          title={props.title}
          under={
            <View style={{flexDirection: 'row', height: 48}}>
              <ValueSlider
                label={props.title}
                value={props.slide.value}
                min={props.slide.min}
                max={props.slide.max}
                step={props.slide.step}
                onChange={v =>
                  (props.slide.onPreview ?? props.slide.onChange)(v)
                }
                onChangeEnd={v => props.slide.onChange(v)}
              />
            </View>
          }
        />
      }
    >
      <SettingRow icon={props.icon} title={props.title} slide={props.slide} />
    </If>
  );
}

/** A slider drawn where it stands, its value beside the name, over a
 * playing video: each move shows and letting go keeps it. A TV's remote
 * steps it with minus and plus. */
export function InlineSlide(props: {title: string; slide: Slide}) {
  const digits = () => props.slide.digits ?? 0;
  const worded = () =>
    `${props.slide.value.toFixed(digits())}${props.slide.suffix ?? ''}`;
  const step = (by: number) => {
    const {value, min, max, step, onChange} = props.slide;
    onChange(+Math.min(Math.max(value + by * step, min), max).toFixed(2));
  };
  return (
    <View style={{paddingHorizontal: space.md}}>
      <Text style={{fontSize: type.body}}>
        {props.title} · {worded()}
      </Text>
      <If
        when={tv()}
        else={
          <View style={{flexDirection: 'row', height: 48}}>
            <ValueSlider
              label={props.slide.label ?? props.title}
              value={props.slide.value}
              min={props.slide.min}
              max={props.slide.max}
              step={props.slide.step}
              onChange={v =>
                (props.slide.onPreview ?? props.slide.onChange)(+v.toFixed(2))
              }
              onChangeEnd={v => props.slide.onChange(+v.toFixed(2))}
            />
          </View>
        }
      >
        <View style={{flexDirection: 'row', gap: space.sm}}>
          <Button label="−" variant="ghost" onPress={() => step(-1)} />
          <Button label="+" variant="ghost" onPress={() => step(1)} />
        </View>
      </If>
    </View>
  );
}

/** A plain row that is ticked, its box at the end (`CheckboxListTile`). */
export function PlainTick(props: {
  look?: keyof typeof PLAIN;
  pad?: RowPad;
  title: string;
  subtitle?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <PlainRow
      faint
      role="checkbox"
      look={props.look}
      pad={props.pad}
      title={props.title}
      subtitle={props.subtitle}
      checked={props.checked}
      disabled={props.disabled}
      onPress={() => props.onChange(!props.checked)}
    >
      <TickBox checked={props.checked} disabled={props.disabled} />
    </PlainRow>
  );
}

/** A plain row that is a switch (`SwitchListTile`). */
export function PlainSwitch(props: {
  leading?: JSX.Element;
  title: string;
  subtitle: string;
  look?: keyof typeof PLAIN;
  top?: boolean;
  pad?: RowPad;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <PlainRow
      role="switch"
      pad={props.pad}
      look={props.look}
      leading={props.leading}
      title={props.title}
      subtitle={props.subtitle}
      top={props.top}
      checked={props.checked}
      disabled={props.disabled}
      onPress={() => props.onChange(!props.checked)}
    >
      <View importantForAccessibility="no-hide-descendants">
        <OnOff
          inRow
          label={props.title}
          checked={props.checked}
          disabled={props.disabled}
          onChange={props.onChange}
        />
      </View>
    </PlainRow>
  );
}
