// The small parts of the learning pack's dark glass over a video: tabs, a
// step of the study, a panel's section, and a switch of its options
// (lib/ui/learning_drawer.dart, lib/ui/study_bar.dart).
import {type JSX, Text, View} from 'nsh';
import {RippleButton} from './Ripple';
import {cardInk, cardQuiet, WORD_COLORS} from './GlassCard';
import {Icon} from './Icon';
import {Button} from './Button';
import {OnOff} from './OnOff';
import {Meter} from './Panel';
import {moving, space, type, fingers, pressTarget} from './tokens';
import {tint} from './colors';

/** The green of what is learnt, and the wash it is drawn on. */
const GREEN = () => WORD_COLORS.learning;
const EDGE = () => tint('on-video', 0.14);

/** Equal tabs with an underline in green under the chosen one. */
export function LearnTabs(props: {
  items: {value: string; label: string}[];
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <View
      role="tablist"
      style={{
        flexDirection: 'row',
        borderBottomWidth: 1,
        borderBottomColor: EDGE(),
        paddingHorizontal: space.md,
      }}
    >
      <Each of={props.items}>
        {item => (
          <RippleButton
            role="tab"
            accessibilityLabel={item().label}
            accessibilityState={{selected: props.value === item().value}}
            onPress={() => props.onChange(item().value)}
            class={`hover:bg-on-video/10 focus-visible:ring-2 focus-visible:ring-ring ${moving('transition-colors')}`}
            style={{
              flex: 1,
              minHeight: fingers() ? pressTarget : 40,
              alignItems: 'center',
              justifyContent: 'center',
              paddingHorizontal: space.xs,
              borderBottomWidth: 2.5,
              borderBottomColor:
                props.value === item().value ? GREEN() : 'transparent',
            }}
          >
            <Text
              style={{
                color: props.value === item().value ? cardInk() : cardQuiet(),
                fontSize: type.body,
                fontWeight: props.value === item().value ? '700' : '500',
                numberOfLines: 1,
              }}
            >
              {item().label}
            </Text>
          </RippleButton>
        )}
      </Each>
    </View>
  );
}

/** A titled part of a glass panel. */
export function LearnSection(props: {title?: string; children?: JSX.Element}) {
  return (
    <View style={{gap: space.sm}}>
      <If when={props.title}>
        <Text
          role="header"
          style={{
            color: cardQuiet(),
            fontSize: type.caption,
            fontWeight: '600',
          }}
        >
          {props.title}
        </Text>
      </If>
      {props.children}
    </View>
  );
}

/** A quiet box on the glass: a stat, a line, a notice. */
export function LearnBox(props: {glow?: boolean; children?: JSX.Element}) {
  return (
    <View
      style={{
        gap: space.sm,
        padding: space.md,
        borderRadius: 12,
        borderWidth: 1,
        borderColor: props.glow ? GREEN() : EDGE(),
        backgroundColor: props.glow
          ? tint('learn', 0.08)
          : tint('on-video', 0.05),
      }}
    >
      {props.children}
    </View>
  );
}

/** A box on the glass that can be pressed, named [label]. */
export function LearnTap(props: {
  label: string;
  onPress: () => void;
  glow?: boolean;
  children?: JSX.Element;
}) {
  return (
    <RippleButton
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class={`${props.glow ? '' : 'hover:bg-on-video/10'} ${moving('transition-colors')} focus-visible:ring-2 focus-visible:ring-ring`}
      style={{
        alignItems: 'stretch',
        gap: space.xs,
        padding: space.md,
        borderRadius: 12,
        borderWidth: 1,
        borderColor: props.glow ? GREEN() : EDGE(),
        backgroundColor: props.glow
          ? tint('learn', 0.08)
          : tint('on-video', 0.05),
      }}
    >
      {props.children}
    </RippleButton>
  );
}

/** How far a step of the study is: its mark, its words and its count. */
export interface StepProps {
  number: number;
  title: string;
  detail: string;
  state: 'done' | 'now' | 'later';
  /** What is done in this part, in words, and how far from 0 to 1. */
  count?: {text: string; value: number};
  /** What the running step says of itself. */
  live?: JSX.Element;
  onPress?: () => void;
  /** Only the number and title, in a pill. */
  compact?: boolean;
}

/** One of the four steps: a number (a tick once done), what it asks and
 * how much of the part is complete; pressed, it goes there. */
export function StepCard(props: StepProps) {
  const done = () => props.state === 'done';
  const now = () => props.state === 'now';
  const body = (
    <View
      style={{
        flexDirection: 'row',
        alignItems: props.compact ? 'center' : 'flex-start',
        gap: props.compact ? space.xs : space.md,
        padding: props.compact ? space.xs : space.md,
        borderRadius: 12,
        borderWidth: now() ? 1.5 : 1,
        borderColor: now() ? GREEN() : done() ? tint('learn', 0.35) : EDGE(),
        backgroundColor: now() ? tint('learn', 0.08) : tint('on-video', 0.05),
      }}
    >
      <View
        style={{
          width: 26,
          height: 26,
          borderRadius: 13,
          alignItems: 'center',
          justifyContent: 'center',
          borderWidth: props.state === 'later' ? 1 : 0,
          borderColor: EDGE(),
          backgroundColor: now()
            ? GREEN()
            : done()
              ? tint('learn', 0.14)
              : 'transparent',
        }}
      >
        <Text
          style={{
            color: now()
              ? tint('learn-foreground')
              : done()
                ? GREEN()
                : cardQuiet(),
            fontSize: type.body,
            fontWeight: '700',
          }}
        >
          {String(props.number)}
        </Text>
      </View>
      <View style={{flex: 1, gap: 2}}>
        <Text
          style={{color: cardInk(), fontSize: type.body, fontWeight: '700'}}
        >
          {props.title}
        </Text>
        <If when={!props.compact}>
          <Text style={{color: cardQuiet(), fontSize: type.caption}}>
            {props.detail}
          </Text>
        </If>
        {props.live}
      </View>
      <If when={props.count && !done()}>
        <View style={{width: 76, gap: space.xs, alignItems: 'flex-end'}}>
          <Text
            style={{
              color: now() ? cardInk() : cardQuiet(),
              fontSize: type.caption,
              fontVariant: ['tabular-nums'],
            }}
          >
            {props.count!.text}
          </Text>
          <View style={{alignSelf: 'stretch'}}>
            <Meter value={props.count!.value} color={GREEN()} height={4} />
          </View>
        </View>
      </If>
      <If when={done() && !props.compact}>
        <View
          style={{
            width: 22,
            height: 22,
            borderRadius: 11,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundColor: GREEN(),
          }}
        >
          <Icon name="check" size={14} color={tint('learn-foreground')} />
        </View>
      </If>
    </View>
  );
  return (
    <If
      when={props.onPress}
      else={
        <View
          accessible
          accessibilityLabel={`${props.number}. ${props.title}, ${props.detail}`}
        >
          {body}
        </View>
      }
    >
      {press => (
        <RippleButton
          accessibilityLabel={`${props.number}. ${props.title}, ${props.detail}`}
          accessibilityState={{selected: now()}}
          onPress={press()}
          class={`rounded-xl hover:opacity-90 focus-visible:ring-2 focus-visible:ring-ring ${moving('transition-opacity')}`}
          style={{alignItems: 'stretch'}}
        >
          {body}
        </RippleButton>
      )}
    </If>
  );
}

/** A switch of the panel's options, its [label] beside it. */
export function LearnOption(props: {
  label: string;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        minHeight: 36,
      }}
    >
      <Text style={{flex: 1, color: cardInk(), fontSize: type.body}}>
        {props.label}
      </Text>
      <OnOff
        label={props.label}
        checked={props.checked}
        onChange={props.onChange}
      />
    </View>
  );
}

/** A row of choices on the glass, the chosen one in green. */
export function LearnChoices<T>(props: {
  label: string;
  items: T[];
  text: (item: T) => string;
  chosen: (item: T) => boolean;
  onPick: (item: T) => void;
}) {
  return (
    <View
      role="radiogroup"
      accessibilityLabel={props.label}
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        gap: space.xs,
        alignItems: 'center',
      }}
    >
      <Each of={props.items}>
        {item => (
          <Button
            label={props.text(item())}
            size="sm"
            variant={props.chosen(item()) ? 'learn' : 'soft'}
            active={props.chosen(item())}
            onPress={() => props.onPick(item())}
          />
        )}
      </Each>
    </View>
  );
}
