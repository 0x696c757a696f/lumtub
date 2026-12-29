// A translation shown beside its original, in one of the translation
// styles (Flutter's TranslationView): quote, plain, highlight, underline,
// box, or blurred until pointed at, focused or pressed (listening practice).
import {type JSX, signal, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import {space, fingerSize} from './tokens';

/** The class the translation's own text adds: muted, and underlined in the
 * underline style. */
export function translationText(style: string): string {
  return style === 'underline'
    ? 'text-muted-foreground underline decoration-dashed decoration-primary/70'
    : 'text-muted-foreground';
}

export function TranslationView(props: {
  style: string;
  label: string;
  children: JSX.Element;
}) {
  const revealed = signal(false);
  const frame: Record<string, string> = {
    quote: 'border-s-2 border-primary/60',
    highlight: 'bg-primary/15 rounded-(--radius)',
    box: 'border border-dashed border-primary/60 rounded-(--radius)',
  };
  const padded = () =>
    props.style === 'quote'
      ? {paddingStart: space.sm}
      : props.style in frame
        ? {paddingHorizontal: space.sm, paddingVertical: space.xs}
        : {};
  return (
    <If
      when={props.style === 'blur'}
      else={
        <View class={frame[props.style] ?? ''} style={padded()}>
          {props.children}
        </View>
      }
    >
      <BaseButton
        accessibilityLabel={props.label}
        class={`${fingerSize()} ${revealed() ? '' : 'blur-xs hover:blur-none focus-visible:blur-none'}`}
        style={{alignItems: 'stretch'}}
        onPress={() => revealed.set(!revealed())}
      >
        {props.children}
      </BaseButton>
    </If>
  );
}
