import {
  effect,
  type JSX,
  Scroll,
  type ScrollRef,
  signal,
  untracked,
  View,
} from 'nsh';
import {tick} from '../app/haptics';
import {tr} from '../app/l10n';
import {tv} from '../app/tv';
import {Button} from './Button';
import {Choice} from './Choice';
import {Chips} from './Chips';
import {FittingTabs, labelWidth, tabsScroll} from './FittingTabs';
import {createGlide} from './Glide';
import type {IconName} from './icons';
import {motionReduced, space} from './tokens';

/** How far a strip fades at an edge it goes on past. */
const FADE = 32;

/** The button after a line of choices that does not fit, which lists every
 * one. */
function ShowAll<T>(props: {
  items: T[];
  label: (item: T) => string;
  selected: (item: T) => boolean;
  onPick: (item: T) => void;
}) {
  return (
    <Choice
      icon="caretDown"
      bare
      sheet
      label={tr('Show all')}
      items={props.items.map((item, i) => ({
        value: String(i),
        title: props.label(item),
      }))}
      value={String(props.items.findIndex(i => props.selected(i)))}
      onChange={i => props.onPick(props.items[Number(i)])}
    />
  );
}

/** Chips in one line that scrolls sideways (the Flutter app's `ChipStrip`):
 * one mark travels to the chip chosen, which is kept in the middle, and when
 * they do not all fit a button lists every one. [trailing] stands after the
 * line and never scrolls away. */
export function ChipStrip<T>(props: {
  items: T[];
  label: (item: T) => string;
  selected: (item: T) => boolean;
  onPick: (item: T) => void;
  icon?: (item: T) => IconName | undefined;
  /** What a long press or a right click on a chip does, if anything. */
  onHold?: (item: T) => (() => void) | undefined;
  /** Lower chips (`VisualDensity.compact`). */
  compact?: boolean;
  trailing?: JSX.Element;
}) {
  let scroll: ScrollRef | undefined;
  const room = signal(0);
  const content = signal(0);
  const overflows = () => room() > 0 && content() > room() + 1;
  const chosen = () => String(props.items.findIndex(i => props.selected(i)));
  const glide = createGlide(chosen);
  const pick = (item: T) => {
    if (!props.selected(item)) tick();
    props.onPick(item);
  };
  // The remote's own focus moves a TV's strip.
  if (!tv())
    effect(() => {
      const place = glide.place();
      const [seen, all] = [room(), content()];
      if (!place || all <= seen) return;
      const middle = place.x + (place.width - seen) / 2;
      untracked(() =>
        scroll?.scrollTo({
          x: Math.max(0, Math.min(all - seen, middle)),
          animated: !motionReduced(),
        }),
      );
    });
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <Scroll
        ref={(view: ScrollRef) => (scroll = view)}
        horizontal
        scrollbar={false}
        fadingEdgeLength={FADE}
        onLayout={e => room.set(e.bounds.size.width)}
        style={{flexShrink: 1}}
      >
        <View
          ref={glide.container}
          onLayout={e => {
            content.set(e.bounds.size.width);
            glide.laid();
          }}
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <If when={!tv()}>
            <glide.Mark class="bg-chip-selected border border-chip-selected-border rounded-(--radius)" />
          </If>
          <Each of={props.items}>
            {(item, index) => (
              <Button
                label={props.label(item())}
                icon={props.icon?.(item())}
                size={props.compact ? 'sm' : undefined}
                variant={props.selected(item()) ? 'chosen' : 'chip'}
                active={props.selected(item())}
                mark={{
                  place: view => glide.item(String(index()), view),
                  laid: glide.laid,
                  drawn: () => !tv() && glide.ready(),
                }}
                onHold={props.onHold?.(item())}
                onPress={() => pick(item())}
              />
            )}
          </Each>
        </View>
      </Scroll>
      <If when={!tv() && overflows()}>
        <ShowAll
          items={props.items}
          label={props.label}
          selected={props.selected}
          onPick={props.onPick}
        />
      </If>
      {props.trailing}
    </View>
  );
}

/** A segment's padding and border beside its label. */
const SEGMENT_EXTRA = 34;

/** One joined control while every segment fits its label on one line, and
 * underlined tabs once they would not (the Flutter app's
 * `FittingSegments`). */
export function FittingSegments<T extends string>(props: {
  label: string;
  items: T[];
  name: (item: T) => string;
  value: T;
  onPick: (item: T) => void;
}) {
  const room = signal(0);
  const fits = () => {
    const widest = Math.max(
      0,
      ...props.items.map(i => labelWidth(props.name(i))),
    );
    return (widest + SEGMENT_EXTRA) * props.items.length <= room();
  };
  return (
    <View onLayout={e => room.set(e.bounds.size.width)}>
      <If
        when={fits() || tv()}
        else={
          <View style={{flexDirection: 'row', alignItems: 'center'}}>
            <FittingTabs
              label={props.label}
              tabs={props.items.map(i => ({id: i, label: props.name(i)}))}
              value={props.value}
              onChange={id => {
                if (id !== props.value) tick();
                props.onPick(id as T);
              }}
            />
            <If when={tabsScroll(props.items.map(props.name), room())}>
              <ShowAll
                items={props.items}
                label={props.name}
                selected={i => i === props.value}
                onPick={props.onPick}
              />
            </If>
          </View>
        }
      >
        <Chips
          items={props.items}
          segmented
          label={props.name}
          selected={i => i === props.value}
          onPick={props.onPick}
        />
      </If>
    </View>
  );
}
