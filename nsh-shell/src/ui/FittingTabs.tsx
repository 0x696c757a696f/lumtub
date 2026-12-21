import {Scroll, signal, Text, View} from 'nsh';
import {Tab as M3Tab, Tabs as M3Tabs} from 'nsh-m3';
import {tv} from '../app/tv';
import {M3_RING, m3Look} from './m3';
import {Pressable} from './Pressable';
import {moving, space, type} from './tokens';

/** One tab of [FittingTabs]. */
export interface TabItem {
  id: string;
  label: string;
}

/** The labels' padding from the roomiest, as the Flutter app's
 * `FittingTabBar` tries them. */
const PADDINGS = [space.lg, space.md, space.sm, space.xs + 2];
/** The width of a label's glyph at 14 points: wide for Chinese, Japanese
 * and Korean, narrow for the rest. */
const WIDE_GLYPH = 15;
const NARROW_GLYPH = 8;

/** A label's width as the boldest face draws it, near enough to choose how
 * the tabs sit. */
function labelWidth(label: string): number {
  let width = 0;
  for (const char of label)
    width += char.charCodeAt(0) >= 0x2e80 ? WIDE_GLYPH : NARROW_GLYPH;
  return width;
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
      PADDINGS[PADDINGS.length - 1]
    );
  };
  const tab = (entry: TabItem) => (
    <Pressable
      look="tab"
      role="tab"
      accessibilityLabel={entry.label}
      selected={props.value === entry.id}
      onPress={() => props.onChange(entry.id)}
      style={{
        flex: fills() ? 1 : undefined,
        height: height(),
        paddingHorizontal: padding(),
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <View style={{height: '100%', justifyContent: 'center'}}>
        <Text
          class={
            props.value === entry.id
              ? 'text-foreground'
              : 'text-muted-foreground'
          }
          style={{
            fontSize: type.body,
            lineHeight: 20,
            fontWeight: props.value === entry.id ? '600' : '400',
            numberOfLines: 1,
          }}
        >
          {entry.label}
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
            opacity: props.value === entry.id ? 1 : 0,
          }}
        />
      </View>
    </Pressable>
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
              <Scroll horizontal>
                <View style={{flexDirection: 'row'}}>
                  <Each of={props.tabs} key={(t: TabItem) => t.id}>
                    {entry => tab(entry())}
                  </Each>
                </View>
              </Scroll>
            }
          >
            <View style={{flexDirection: 'row'}}>
              <Each of={props.tabs} key={(t: TabItem) => t.id}>
                {entry => tab(entry())}
              </Each>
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
