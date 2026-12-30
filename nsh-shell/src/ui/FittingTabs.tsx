import {
  type AnimatedNode,
  fontScale,
  Scroll,
  signal,
  Text,
  token,
  View,
} from 'nsh';
import {Tab as M3Tab, Tabs as M3Tabs} from 'nsh-m3';
import {rtl} from '../app/l10n';
import {tv} from '../app/tv';
import {M3_RING, m3Look} from './m3';
import {Pressable} from './Pressable';
import {moving, space, type} from './tokens';
import {sideScrolled} from '../app/wheel-back';

/** One tab of [FittingTabs]. */
export interface TabItem {
  id: string;
  label: string;
}

/** The labels' padding from the roomiest, as the Flutter app's
 * `FittingTabBar` tries them. */
const PADDINGS = [space.lg, space.md, space.sm, space.xs + 2];
const LEAST_PADDING = PADDINGS[PADDINGS.length - 1];
/** The smallest the labels get, over their own size, before they scroll. */
const SMALLEST = 0.85;
/** The width of a label's glyph at 14 points: wide for Chinese, Japanese
 * and Korean, narrow for the rest. */
const WIDE_GLYPH = 15;
const NARROW_GLYPH = 8;

/** A label's width as the boldest face draws it, near enough to choose how
 * the tabs sit. */
export function labelWidth(label: string): number {
  let width = 0;
  for (const char of label)
    width += char.charCodeAt(0) >= 0x2e80 ? WIDE_GLYPH : NARROW_GLYPH;
  return width * fontScale();
}

/** How large the labels of tabs with the least padding are to stand in
 * [room], over their own size: 1 or more when they fit as they are. */
export function tabsShrink(labels: string[], room: number): number {
  const words = labels.reduce((sum, l) => sum + labelWidth(l), 0);
  return (room - 2 * LEAST_PADDING * labels.length) / Math.max(1, words);
}

/** Whether tabs of these [labels] scroll in [room]. */
export function tabsScroll(labels: string[], room: number): boolean {
  return room > 0 && tabsShrink(labels, room) < SMALLEST;
}

/** The moving underline's width before it is scaled to a label's. */
const LINE = 100;
/** How finely the underline's way between two tabs is sampled. */
const STEPS = 8;

/** The underline's transform along [position] (tabs), over labels from
 * [ends] to [ends]: it stretches as it goes, the end ahead leaving first
 * (Material's elastic indicator, `_applyElasticEffect`). */
function slide(position: AnimatedNode, ends: number[][]) {
  const inputRange: number[] = [];
  const centers: number[] = [];
  const scales: number[] = [];
  for (let step = 0; step <= (ends.length - 1) * STEPS; step++) {
    const tab = Math.min(Math.floor(step / STEPS), ends.length - 2);
    const t = step / STEPS - tab;
    const [from, to] = [ends[tab], ends[tab + 1]];
    const left =
      from[0] + (to[0] - from[0]) * (1 - Math.cos((t * Math.PI) / 2));
    const right = from[1] + (to[1] - from[1]) * Math.sin((t * Math.PI) / 2);
    inputRange.push(step / STEPS);
    centers.push((left + right - LINE) / 2);
    scales.push((right - left) / LINE);
  }
  return [
    {translateX: position.interpolate({inputRange, outputRange: centers})},
    {scaleX: position.interpolate({inputRange, outputRange: scales})},
  ];
}

/** A row of tabs under which the chosen one has an underline (the Flutter
 * app's `FittingTabBar`): they share the width when every label fits its
 * share, else sit side by side with less padding and scroll when still too
 * wide. In the Legacy look they are nsh-m3's tabs. [height] is a tab's. */
export function FittingTabs(props: {
  label: string;
  tabs: TabItem[];
  value: string | undefined;
  onChange: (id: string) => void;
  height?: number;
  /** Which tab the pages under are at, between two on the way: one
   * underline that follows it, in place of each tab's own. */
  position?: () => AnimatedNode | undefined;
}) {
  const room = signal(0);
  const height = () => props.height ?? 40;
  const fills = () => {
    const widest = Math.max(0, ...props.tabs.map(t => labelWidth(t.label)));
    return widest + 2 * PADDINGS[0] <= room() / Math.max(1, props.tabs.length);
  };
  const padding = () => {
    if (fills()) return PADDINGS[0];
    const total = props.tabs.reduce((sum, t) => sum + labelWidth(t.label), 0);
    return (
      PADDINGS.find(p => total + 2 * p * props.tabs.length <= room()) ??
      LEAST_PADDING
    );
  };
  const size = () => {
    const shrink = tabsShrink(
      props.tabs.map(t => t.label),
      room(),
    );
    return shrink >= SMALLEST && shrink < 1 ? type.body * shrink : type.body;
  };
  /** Where each tab and its label lie, for the underline that moves. */
  const boxes = signal<Record<string, {x?: number; label?: number[]}>>({});
  const measured = (id: string, part: {x?: number; label?: number[]}) =>
    boxes.set({...boxes(), [id]: {...boxes()[id], ...part}});
  const line = () => {
    const position = props.position?.();
    if (!position || props.tabs.length < 2) return undefined;
    const all = boxes();
    const ends: number[][] = [];
    for (const t of props.tabs) {
      const box = all[t.id];
      if (box?.x === undefined || !box.label) return undefined;
      const left = box.x + box.label[0];
      ends.push([left, left + box.label[1]]);
    }
    return slide(position, ends);
  };
  const underline = (
    <If when={line()}>
      {moved => (
        <View
          accessible={false}
          testID="tab-underline"
          class="bg-foreground rounded-t-full"
          style={{
            position: 'absolute',
            // The left edge in either direction: tabs are measured from it.
            ...(rtl() ? {right: 0} : {left: 0}),
            bottom: 0,
            height: 3,
            width: LINE,
            transform: moved(),
          }}
        />
      )}
    </If>
  );
  /** A label's colour between two tabs on the way, as `TabBar` blends it
   * with the underline. */
  const blend = (id: string) => {
    const position = line() && props.position?.();
    if (!position) return undefined;
    const at = props.tabs.findIndex(t => t.id === id);
    const [rest, chosen] = [token('muted-foreground'), token('foreground')];
    return position.interpolate({
      inputRange: [at - 1, at, at + 1],
      outputRange: [String(rest), String(chosen), String(rest)],
      extrapolate: 'clamp',
    });
  };
  const tab = (entry: () => TabItem) => (
    <View
      style={{flex: fills() ? 1 : undefined}}
      onLayout={e => measured(entry().id, {x: e.bounds.origin.x})}
    >
      <Pressable
        look="tab"
        role="tab"
        accessibilityLabel={entry().label}
        selected={props.value === entry().id}
        onPress={() => props.onChange(entry().id)}
        style={{
          height: height(),
          paddingHorizontal: padding(),
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <View
          style={{height: '100%', justifyContent: 'center'}}
          onLayout={e =>
            measured(entry().id, {
              label: [e.bounds.origin.x, e.bounds.size.width],
            })
          }
        >
          <Text
            class={
              props.value === entry().id
                ? 'text-foreground'
                : 'text-muted-foreground'
            }
            style={{
              color: blend(entry().id),
              fontSize: size(),
              lineHeight: 20,
              fontWeight: props.value === entry().id ? '600' : '400',
              numberOfLines: 1,
            }}
          >
            {entry().label}
          </Text>
          <View
            accessible={false}
            class={`bg-foreground rounded-t-full ${moving('transition-opacity duration-200')}`}
            style={{
              position: 'absolute',
              left: 0,
              right: 0,
              bottom: 0,
              height: 3,
              opacity: !line() && props.value === entry().id ? 1 : 0,
            }}
          />
        </View>
      </Pressable>
    </View>
  );
  return (
    <If
      when={m3Look() && !tv()}
      else={
        <View
          role="tablist"
          accessibilityLabel={props.label}
          style={{flex: 1}}
          onLayout={e => room.set(e.bounds.size.width)}
        >
          <If
            when={fills()}
            else={
              <Scroll horizontal scrollbar={false} onScroll={sideScrolled}>
                <View style={{flexDirection: 'row'}}>
                  <Each of={props.tabs} key={(t: TabItem) => t.id}>
                    {tab}
                  </Each>
                  {underline}
                </View>
              </Scroll>
            }
          >
            <View style={{flexDirection: 'row'}}>
              <Each of={props.tabs} key={(t: TabItem) => t.id}>
                {tab}
              </Each>
              {underline}
            </View>
          </If>
        </View>
      }
    >
      <View style={{flex: 1}}>
        <M3Tabs variant="secondary" accessibilityLabel={props.label}>
          <Each of={props.tabs} key={(t: TabItem) => t.id}>
            {entry => (
              <M3Tab
                class={M3_RING}
                label={entry().label}
                selected={props.value === entry().id}
                onPress={() => props.onChange(entry().id)}
              />
            )}
          </Each>
        </M3Tabs>
      </View>
    </If>
  );
}
