import {
  cleanup,
  type JSX,
  keymap,
  List,
  type ListRef,
  PanResponder,
  signal,
  type TouchProps,
  View,
} from 'nsh';
import {rectOf} from '../app/stage';
import {tr} from '../app/l10n';
import {tv} from '../app/tv';
import {Button} from './Button';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {smoothWheel, moving, pressTarget, space} from './tokens';

/** How near an edge of the list a row held there scrolls it, in points, and
 * how far each time. */
const EDGE = 40;
const EDGE_STEP = 8;
/** How often it scrolls while held there, in milliseconds. */
const EDGE_EVERY = 16;

/** Rows of one height put in order by the handle at their start, or their
 * end (the Flutter app's `ReorderableListView`): the row held follows the pointer and
 * the others make room. The arrow keys move the row whose handle has the
 * focus, and a TV has a button for each way. */
export function ReorderList<T>(props: {
  items: T[];
  keyOf: (item: T) => string;
  labelOf: (item: T) => string;
  rowHeight: number;
  /** Its height where there is room, over its rows' own. */
  height?: number;
  /** The item at the first place goes to the second. */
  onMove: (from: number, to: number) => void;
  /** The handle stands after the row's own parts. */
  atEnd?: boolean;
  /** Stands for the handle while there is only one row. */
  alone?: IconName;
  row: (item: () => T, index: () => number) => JSX.Element;
}) {
  let list: ListRef | undefined;
  let offset = 0;
  /** The height it was laid out with. */
  let tall = 0;
  let edges = {top: 0, bottom: 0};
  let scrolling: ReturnType<typeof setInterval> | undefined;
  /** The row held, how far it was dragged, and the scroll it began at. */
  const held = signal<{at: number; by: number} | undefined>(undefined);
  const last = () => props.items.length - 1;
  const target = () => {
    const drag = held();
    if (!drag) return -1;
    const steps = Math.round(drag.by / props.rowHeight);
    return Math.max(0, Math.min(last(), drag.at + steps));
  };
  /** How far the row at [index] stands from its place while one is held. */
  const shift = (index: number) => {
    const drag = held();
    if (!drag) return 0;
    if (index === drag.at) return drag.by;
    const to = target();
    if (index > drag.at && index <= to) return -props.rowHeight;
    if (index < drag.at && index >= to) return props.rowHeight;
    return 0;
  };
  const still = () => {
    clearInterval(scrolling);
    scrolling = undefined;
  };
  cleanup(still);
  const grip = (index: () => number) => {
    let from = 0;
    let moved = 0;
    const place = () => held.set({at: index(), by: moved + offset - from});
    const scrollBy = (step: number) => {
      const end = props.items.length * props.rowHeight - tall;
      const next = Math.max(0, Math.min(end, offset + step));
      if (next === offset) return;
      offset = next;
      list?.scrollToOffset({offset, animated: false});
      place();
    };
    return PanResponder.create({
      onStartShouldSetPanResponder: () => true,
      onPanResponderGrant: () => {
        from = offset;
        moved = 0;
        held.set({at: index(), by: 0});
        void rectOf(list).then(rect => {
          if (rect) edges = {top: rect.y, bottom: rect.y + rect.height};
        });
      },
      onPanResponderMove: (_, g) => {
        moved = g.dy;
        place();
        still();
        const up = g.moveY < edges.top + EDGE;
        if (up || g.moveY > edges.bottom - EDGE)
          scrolling = setInterval(
            () => scrollBy(up ? -EDGE_STEP : EDGE_STEP),
            EDGE_EVERY,
          );
      },
      onPanResponderRelease: () => {
        still();
        const at = index();
        const to = target();
        held.set(undefined);
        if (to >= 0 && to !== at) props.onMove(at, to);
      },
      onPanResponderTerminate: () => {
        still();
        held.set(undefined);
      },
    });
  };
  const step = (index: number, by: number) => {
    const to = index + by;
    if (to >= 0 && to <= last()) props.onMove(index, to);
  };
  const stepButton = (
    item: () => T,
    index: () => number,
    by: -1 | 1,
  ): JSX.Element => (
    <Button
      label={tr(by < 0 ? 'Move up' : 'Move down')}
      accessibilityLabel={`${tr(by < 0 ? 'Move up' : 'Move down')}: ${props.labelOf(item())}`}
      icon={by < 0 ? 'caretUp' : 'caretDown'}
      iconOnly
      variant="ghost"
      size="sm"
      disabled={index() === (by < 0 ? 0 : last())}
      onPress={() => step(index(), by)}
    />
  );
  const handle = (item: () => T, index: () => number) => (
    <If
      when={!tv()}
      else={
        <>
          {stepButton(item, index, -1)}
          {stepButton(item, index, 1)}
        </>
      }
    >
      <Handle
        pan={grip(index).panHandlers}
        label={props.labelOf(item())}
        icon={props.atEnd ? 'equals' : 'dotsSixVertical'}
        end={props.atEnd}
        height={Math.min(props.rowHeight, pressTarget)}
        onStep={by => step(index(), by)}
      />
    </If>
  );
  return (
    <List
      smoothWheel={smoothWheel()}
      ref={(view: ListRef) => (list = view)}
      each={props.items}
      keyExtractor={(item: T) => props.keyOf(item)}
      estimatedItemSize={props.rowHeight}
      onScroll={e => {
        offset = e.offset.y;
      }}
      onLayout={e => {
        tall = e.bounds.size.height;
      }}
      style={{
        height: props.height ?? props.items.length * props.rowHeight,
        flexShrink: 1,
      }}
    >
      {(item, index) => (
        <View
          class={
            held()?.at === index()
              ? 'bg-popover rounded-(--radius) shadow-lg'
              : held()
                ? moving('transition-transform duration-200')
                : undefined
          }
          style={{
            height: props.rowHeight,
            zIndex: held()?.at === index() ? 1 : 0,
            transform: [{translateY: shift(index())}],
            flexDirection: 'row',
            alignItems: 'center',
          }}
        >
          <If when={!props.atEnd}>
            <View style={{flexDirection: 'row', marginEnd: space.lg}}>
              <If
                when={last() === 0 ? props.alone : undefined}
                else={handle(item, index)}
              >
                {icon => (
                  <Icon name={icon()} size={24} tone="muted-foreground" />
                )}
              </If>
            </View>
          </If>
          {props.row(item, index)}
          <If when={props.atEnd}>{handle(item, index)}</If>
        </View>
      )}
    </List>
  );
}

/** What a row is dragged by; the arrow keys move the row while it has the
 * focus. */
function Handle(props: {
  pan: TouchProps;
  label: string;
  icon: IconName;
  /** Stands after the row, narrower, at the page's edge. */
  end?: boolean;
  height: number;
  onStep: (by: -1 | 1) => void;
}) {
  let unbind: (() => void) | undefined;
  const letGo = () => {
    unbind?.();
    unbind = undefined;
  };
  cleanup(letGo);
  return (
    <View
      {...props.pan}
      focusable
      role="button"
      accessibilityLabel={`${tr('Drag to reorder')}: ${props.label}`}
      accessibilityActions={[
        {name: 'up', label: tr('Move up')},
        {name: 'down', label: tr('Move down')},
      ]}
      onAccessibilityAction={e => props.onStep(e.actionName === 'up' ? -1 : 1)}
      onFocus={() => {
        letGo();
        unbind = keymap.bind({
          up: () => props.onStep(-1),
          down: () => props.onStep(1),
        });
      }}
      onBlur={letGo}
      class="rounded-(--radius) focus-visible:ring-2 focus-visible:ring-ring"
      hitSlop={props.end ? {right: space.xl} : undefined}
      style={{
        width: props.end ? 24 : 32,
        height: props.height,
        alignItems: props.end ? 'flex-start' : 'center',
        justifyContent: 'center',
      }}
    >
      <Icon
        name={props.icon}
        size={props.end ? 20 : 24}
        tone={props.end ? 'foreground' : 'muted-foreground'}
      />
    </View>
  );
}
