import {colorScheme, type JSX, Text, View} from 'nsh';
import {Surface} from './Surface';
import {space, type} from './tokens';

/** A card of the learning pages (`LearningSurface`): a skin card holding
 * [children], with a [title] and what goes [trailing] it above. */
export function Panel(props: {
  title?: string;
  trailing?: JSX.Element;
  width?: number;
  children?: JSX.Element;
}) {
  return (
    <Surface
      part="card"
      class="rounded-(--radius-lg) border border-border"
      style={{width: props.width, padding: space.lg, gap: space.md}}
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

const INKS: Record<Ink, [string, string]> = {
  learning: ['#0b7a54', '#5ee0a0'],
  hard: ['#9a5b00', '#ffc23d'],
  forgot: ['#c62828', '#ff7a7a'],
  good: ['#1f63b8', '#7cc4ff'],
  easy: ['#0b7a54', '#5ee0a0'],
  tooHard: ['#c62828', '#ff7a7a'],
  hardest: ['#b34700', '#ff9f5a'],
};

/** The colour of [ink] under the light or dark appearance. */
export function inkOf(ink: Ink): string {
  return INKS[ink][colorScheme() === 'dark' ? 1 : 0];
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
