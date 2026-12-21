import {type JSX, Text, View} from 'nsh';
import {Surface} from './Surface';
import {space, type} from './tokens';
import {type ColorRole, tint} from './colors';

/** A card of the learning pages (`LearningSurface`): a skin card holding
 * [children], with a [title] and what goes [trailing] it above. */
export function Panel(props: {
  title?: string;
  trailing?: JSX.Element;
  width?: number;
  /** Fills the height its parent gives (a card holding a scroll). */
  fill?: boolean;
  children?: JSX.Element;
}) {
  return (
    <Surface
      part="card"
      class="rounded-(--radius-lg) border border-border"
      style={{
        width: props.width,
        flex: props.fill ? 1 : undefined,
        padding: space.lg,
        gap: space.md,
      }}
    >
      <If when={props.title}>
        {title => (
          <View
            style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
          >
            <Text
              role="header"
              class="text-foreground"
              style={{
                flex: 1,
                fontSize: type.title,
                fontWeight: '600',
                numberOfLines: 1,
              }}
            >
              {title()}
            </Text>
            {props.trailing}
          </View>
        )}
      </If>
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
      class="bg-muted"
      style={{height: height(), borderRadius: height() / 2, overflow: 'hidden'}}
    >
      <View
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
