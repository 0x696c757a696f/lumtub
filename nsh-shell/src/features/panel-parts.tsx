// The panel over the player and the rows it is built from
// (lib/ui/player_panel.dart): it slides in from the window's far edge
// while the video keeps playing beside it; a phone held upright gets a
// sheet from the bottom instead, up to the video.

import {
  cleanup,
  context,
  effect,
  type JSX,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {Sheet} from 'nsh/base';
import {watchesLikePhone} from '../app/form';
import {rtl, tr} from '../app/l10n';
import {tv, TvLayer} from '../app/tv';
import {
  Button,
  Chips,
  escapeCloses,
  Icon,
  type IconName,
  moving,
  OnOff,
  Pressable,
  RippleButton,
  space,
  STATE_LAYER,
  tint,
  type,
} from '../ui';

/** A panel's width unless it asks for its own, in points. */
const PANEL_WIDTH = 400;
/** What a panel leaves of a narrow window beside it. */
const LEFT_BESIDE = 24;
/** A heading's least height, the same with and without buttons. */
const HEADING = 52;
/** The dimming of what is beside a panel (`Colors.black26`). */
const BESIDE = 0.26;
/** A switch tile's width, and its corner (`PanelToggle`). */
const TOGGLE = {width: 116, radius: 8};
/** The actions of a heading are named where it has this much room for the
 * title with the close button, and for each of them
 * (`PanelHeader.labelsFit`). */
const TITLE_ROOM = 168;
const ACTION_ROOM = 200;

/** The width of the window's side a panel lies over (the right, or the left
 * where the text runs from there), 0 for none: the picture makes room for
 * it (`videoObstruction`). */
export const panelCovers = signal(0);
/** The panel that is the one meant: another may still be sliding away. */
let covering: object | undefined;

/** Whether the panel made under it is wanted, and how it says that it has
 * slid away. */
const PanelState = context<{open: () => boolean; gone: () => void}>({
  open: () => true,
  gone: () => undefined,
});

/** Shows the panel [children] makes [when] it is wanted, and keeps it while
 * it slides away. */
export function Panel(props: {when: boolean; children: () => JSX.Element}) {
  const kept = signal(false);
  effect(() => {
    if (props.when) kept.set(true);
  });
  return (
    <If when={props.when || kept()}>
      <PanelState.Provider
        value={{open: () => props.when, gone: () => kept.set(false)}}
      >
        {props.children()}
      </PanelState.Provider>
    </If>
  );
}

/** A button in a panel's heading (`PanelAction`). */
export interface PanelAction {
  icon: IconName;
  label: string;
  onPress: () => void;
}

/** A panel over the player (`showPlayerPanel`): its title, [actions] and
 * close button over [children]; Escape, Back and a press beside it close
 * it, and on a phone a swipe down. */
export function PlayerPanel(props: {
  title: string;
  width?: number;
  actions?: PanelAction[];
  onClose: () => void;
  children: JSX.Element;
}) {
  const state = PanelState();
  const below = () => {
    const window = windowSize();
    return watchesLikePhone() && window.height > window.width;
  };
  const width = () =>
    Math.min(props.width ?? PANEL_WIDTH, windowSize().width - LEFT_BESIDE);
  /** The room under a video across the top, or half the window. */
  const height = () => {
    const window = windowSize();
    return Math.max(window.height / 2, window.height - (window.width * 9) / 16);
  };
  const own = {};
  const uncover = () => {
    if (covering === own) panelCovers.set(0);
  };
  effect(() => {
    if (!state.open() || below()) return uncover();
    covering = own;
    panelCovers.set(width());
  });
  cleanup(uncover);
  escapeCloses(state.open, () => props.onClose());
  const named = () =>
    TITLE_ROOM + ACTION_ROOM * (props.actions?.length ?? 0) <=
    (below() ? windowSize().width : width());
  return (
    <Sheet
      open={state.open()}
      side={below() ? 'bottom' : rtl() ? 'left' : 'right'}
      closeOnSwipe
      grabber={below()}
      grabberStyle={{
        alignSelf: 'center',
        paddingTop: space.lg,
        paddingBottom: space.md,
        paddingHorizontal: space.xl,
      }}
      grabberContent={
        <View
          class="bg-muted-foreground rounded-full"
          style={{width: 32, height: 4}}
        />
      }
      grabberAccessibilityLabel={tr('Close')}
      accessibilityLabel={props.title}
      backdropStyle={{backgroundColor: tint('video', BESIDE)}}
      popupClass={
        below()
          ? 'bg-popover border-t border-border rounded-t-(--radius-lg)'
          : rtl()
            ? 'bg-popover border-r border-border'
            : 'bg-popover border-l border-border'
      }
      popupStyle={
        below()
          ? {
              height: height(),
              maxHeight: '90%',
              paddingBottom: 'env(safe-area-inset-bottom)',
            }
          : {
              width: width(),
              paddingTop: 'env(safe-area-inset-top)',
              paddingLeft: rtl() ? 'env(safe-area-inset-left)' : 0,
              paddingRight: rtl() ? 0 : 'env(safe-area-inset-right)',
              paddingBottom: 'env(safe-area-inset-bottom)',
            }
      }
      onOpenChange={e => !e.open && props.onClose()}
      onClose={() => !untracked(state.open) && state.gone()}
    >
      <TvLayer.Provider value="none">
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            minHeight: HEADING,
            gap: tv() ? space.sm : 0,
            paddingLeft: space.lg,
            paddingRight: space.sm,
            paddingTop: below() ? 0 : space.md,
            paddingBottom: space.xs,
          }}
        >
          <Text
            role="header"
            class="text-popover-foreground"
            style={{
              fontSize: type.title,
              fontWeight: '600',
              flex: 1,
              numberOfLines: 1,
            }}
          >
            {props.title}
          </Text>
          <Each of={props.actions ?? []}>
            {action => (
              <Button
                label={action().label}
                icon={action().icon}
                iconOnly={!named()}
                variant="ghost"
                size={tv() ? undefined : 'sm'}
                onPress={action().onPress}
              />
            )}
          </Each>
          <If when={!below()}>
            <Button
              label={tr('Close')}
              icon="x"
              iconOnly
              variant="ghost"
              onPress={props.onClose}
            />
          </If>
        </View>
        {props.children}
      </TvLayer.Provider>
    </Sheet>
  );
}

/** A heading over a group of rows (`PanelHeading`). */
export function Heading(props: {text: string}) {
  return (
    <Text
      role="header"
      class="text-primary"
      style={{
        fontSize: type.body,
        fontWeight: '600',
        paddingTop: space.lg,
        paddingBottom: space.xs,
        paddingHorizontal: space.lg,
      }}
    >
      {props.text}
    </Text>
  );
}

/** A tile that turns something on and off (`PanelToggle`): its icon over
 * its name, tinted while on. */
export function Toggle(props: {
  label: string;
  icon: IconName;
  on: boolean;
  onPress: () => void;
}) {
  const tone = () =>
    props.on ? 'text-popover-foreground' : 'text-muted-foreground';
  return (
    <RippleButton
      accessibilityLabel={props.label}
      accessibilityState={{selected: props.on}}
      tooltip={props.label}
      onPress={props.onPress}
      class={`${props.on ? 'bg-primary-wash border-primary' : 'border-border'} border ${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring ${moving('transition-colors')}`}
      style={{
        width: TOGGLE.width,
        borderRadius: TOGGLE.radius,
        alignItems: 'center',
        gap: space.xs,
        paddingHorizontal: space.sm,
        paddingVertical: space.md,
      }}
    >
      <Icon
        name={props.icon}
        size={22}
        tone={props.on ? 'primary' : 'muted-foreground'}
      />
      <Text
        class={tone()}
        style={{
          fontSize: type.caption,
          textAlign: 'center',
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </RippleButton>
  );
}

/** A label over chips, one of which is chosen; a press applies at once
 * (`PanelChoices`). [collapsed] shows only the chosen one until the rest
 * is asked for, for a long list such as a video's audio tracks. */
export function Choices<T extends string | number>(props: {
  icon: IconName;
  label: string;
  items: readonly {value: T; title: string}[];
  value: T;
  onPick: (value: T) => void;
  collapsed?: boolean;
}) {
  const all = signal(!props.collapsed);
  const shown = () =>
    all() ? [...props.items] : props.items.filter(i => i.value === props.value);
  return (
    <View
      role="group"
      accessibilityLabel={props.label}
      style={{
        paddingHorizontal: space.lg,
        paddingTop: space.sm,
        paddingBottom: space.xs,
        gap: space.xs,
      }}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Icon name={props.icon} size={18} tone="muted-foreground" />
        <Text
          class="text-popover-foreground"
          style={{fontSize: type.body, flexShrink: 1}}
        >
          {props.label}
        </Text>
      </View>
      <Chips
        items={shown()}
        label={i => i.title}
        selected={i => i.value === props.value}
        onPick={i => i.value !== props.value && props.onPick(i.value)}
        compact={!tv()}
        trailing={
          <If when={props.collapsed && props.items.length > 1}>
            <Button
              label={
                all() ? tr('Collapse') : tr('Show all {0}', props.items.length)
              }
              icon={all() ? 'caretUp' : 'caretDown'}
              size="sm"
              variant="chip"
              onPress={() => all.set(!all())}
            />
          </If>
        }
      />
    </View>
  );
}

/** A row's icon, name and what it does under it. */
function RowText(props: {label: string; detail?: string}) {
  return (
    <View style={{flex: 1, gap: 2}}>
      <Text class="text-popover-foreground" style={{fontSize: type.body}}>
        {props.label}
      </Text>
      <If when={props.detail}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.detail}
        </Text>
      </If>
    </View>
  );
}

/** A row that [opens] something else, or does something once
 * (`PanelLink`). */
export function Link(props: {
  icon: IconName;
  label: string;
  detail?: string;
  opens?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      look="band"
      accessibilityLabel={props.label}
      onPress={props.onPress}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        minHeight: 48,
        paddingHorizontal: space.lg,
        paddingVertical: space.sm,
      }}
    >
      <Icon name={props.icon} size={20} tone="muted-foreground" />
      <RowText label={props.label} detail={props.detail} />
      <If when={props.opens ?? true}>
        <Icon name="caretRight" size={18} tone="muted-foreground" />
      </If>
    </Pressable>
  );
}

/** A row with a switch (`PanelSwitch`), with what it does under it. */
export function Check(props: {
  icon?: IconName;
  label: string;
  detail?: string;
  on: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.lg,
        minHeight: 48,
        paddingHorizontal: space.lg,
        paddingVertical: space.sm,
        opacity: props.disabled ? 0.38 : 1,
      }}
    >
      <If when={props.icon}>
        {name => <Icon name={name()} size={20} tone="muted-foreground" />}
      </If>
      <RowText label={props.label} detail={props.detail} />
      <OnOff
        label={props.label}
        checked={props.on}
        disabled={props.disabled}
        onChange={props.onChange}
      />
    </View>
  );
}
