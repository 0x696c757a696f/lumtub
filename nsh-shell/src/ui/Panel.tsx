import {type JSX, Text, View, type ViewStyle} from 'nsh';
import {Grow} from './Reveal';
import {Icon} from './Icon';
import type {IconName} from './icons';
import {RippleButton} from './Ripple';
import {Surface} from './Surface';
import {fingers, slopFor, space, STATE_LAYER, type} from './tokens';
import {type ColorRole, tint} from './colors';
import {tv} from '../app/tv';

/** How tall a card's title that opens something is at least: its one line
 * of words. A finger reaches as far over and under it as that asks for. */
const TITLE_LEAST = 24;

/** A card of the learning pages (`LearningSurface`): calm, with a hairline
 * and no shadow, holding [children], with a [title] and what goes
 * [trailing] it above (`_CardTitle`). */
export function Panel(props: {
  title?: string;
  /** A line under the title. */
  subtitle?: string;
  /** A quiet icon before the title. */
  icon?: IconName;
  trailing?: JSX.Element;
  /** Opens what the card is about, from its title. */
  onTitle?: () => void;
  width?: number;
  /** Fills the height its parent gives (a card holding a scroll). */
  fill?: boolean;
  /** The room round its content; `space.lg` by default. */
  pad?: number;
  children?: JSX.Element;
}) {
  const head = (title: string) => (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
      <If when={props.icon}>
        {icon => <Icon name={icon()} size={18} tone="muted-foreground" />}
      </If>
      <View style={{flex: 1}}>
        <Text
          role="header"
          class="text-foreground"
          style={{
            fontSize: tv() ? type.titleLarge : type.title,
            fontWeight: '700',
            numberOfLines: 1,
          }}
        >
          {title}
        </Text>
        <If when={props.subtitle}>
          {line => (
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, numberOfLines: 2}}
            >
              {line()}
            </Text>
          )}
        </If>
      </View>
      {props.trailing}
      <If when={props.onTitle}>
        <Icon name="caretRight" size={16} tone="muted-foreground" />
      </If>
    </View>
  );
  return (
    <View
      class="bg-calm rounded-(--radius-lg) border border-border"
      style={{
        width: props.width,
        flex: props.fill ? 1 : undefined,
        padding: props.pad ?? space.lg,
        gap: space.md,
      }}
    >
      <If when={props.title}>
        {title => (
          <If when={props.onTitle} else={head(title())}>
            <RippleButton
              accessibilityLabel={title()}
              hitSlop={
                fingers()
                  ? {top: slopFor(TITLE_LEAST), bottom: slopFor(TITLE_LEAST)}
                  : undefined
              }
              onPress={props.onTitle}
              class={`rounded-(--radius) ${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring`}
              style={{alignItems: 'stretch', paddingVertical: 2}}
            >
              {head(title())}
            </RippleButton>
          </If>
        )}
      </If>
      {props.children}
    </View>
  );
}

/** What a review and a level test lie on (`ReviewPlate`): the skin's panel,
 * or else a learning page's calm card. */
export function Plate(props: {
  /** The room round its content; `space.lg` by default. */
  pad?: number;
  style?: ViewStyle;
  children?: JSX.Element;
}) {
  return (
    <Surface
      part="panel"
      corner="radius-lg"
      plain="bg-calm border border-border"
      style={{padding: props.pad ?? space.lg, gap: space.md, ...props.style}}
    >
      {props.children}
    </Surface>
  );
}

/** What a learning page's numbers and words mean by colour
 * (`LearningStyle`), darker under a light skin. */
export type Ink =
  | 'learning'
  | 'hard'
  | 'forgot'
  | 'good'
  | 'easy'
  | 'tooHard'
  | 'hardest';

const INKS: Record<Ink, ColorRole> = {
  learning: 'ink-learning',
  hard: 'ink-hard',
  forgot: 'ink-forgot',
  good: 'ink-good',
  easy: 'ink-learning',
  tooHard: 'ink-forgot',
  hardest: 'ink-hardest',
};

/** The colour of [ink] under the skin's light or dark side (a fixed role
 * of the theme, darker on a light side). */
export function inkOf(ink: Ink): string {
  return tint(INKS[ink]);
}

/** A thin bar filled to [value] (0 to 1) in [color], the primary colour
 * by default. */
export function Meter(props: {
  value: number;
  color?: string;
  height?: number;
  label?: string;
}) {
  const height = () => props.height ?? 6;
  return (
    <View
      role="progressbar"
      accessibilityLabel={props.label}
      class="bg-foreground/8"
      style={{height: height(), borderRadius: height() / 2, overflow: 'hidden'}}
    >
      <Grow
        across
        class={props.color ? undefined : 'bg-primary'}
        style={{
          width: `${Math.round(Math.min(1, Math.max(0, props.value)) * 100)}%`,
          height: '100%',
          borderRadius: height() / 2,
          backgroundColor: props.color,
        }}
      />
    </View>
  );
}
