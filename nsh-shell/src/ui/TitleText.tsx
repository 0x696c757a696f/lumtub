// A title in a list (Flutter's TitleText): its translation in its place,
// with the original as the tooltip, or both, the second line lighter, as
// Translate titles in lists says.
import {Text, View} from 'nsh';
import {titleTranslation} from '../app/preferences';
import {rests, tip} from './Tip';

export interface TitleStyle {
  fontSize: number;
  fontWeight: '500' | '600';
  lineHeight?: number;
}

/** [translation] is the title's (`translatedTitle`), empty while none. */
export function TitleText(props: {
  text: string;
  translation: string;
  lines: number;
  look: TitleStyle;
}) {
  const translation = () => props.translation;
  const both = () =>
    translation() !== '' &&
    titleTranslation() !== 'replace' &&
    props.lines >= 2;
  const first = () => titleTranslation() === 'translationFirst';
  return (
    <If
      when={both()}
      else={
        <Text
          class="text-foreground"
          // The whole title, where the lines cut it off.
          tooltip={tip(props.text)}
          onMouseEnter={rests}
          style={{...props.look, numberOfLines: props.lines}}
        >
          {translation() || props.text}
        </Text>
      }
    >
      <View
        tooltip={tip(`${translation()}\n${props.text}`)}
        onMouseEnter={rests}
      >
        <Text
          class="text-foreground"
          style={{...props.look, numberOfLines: props.lines - 1}}
        >
          {first() ? translation() : props.text}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{...props.look, fontWeight: '400', numberOfLines: 1}}
        >
          {first() ? props.text : translation()}
        </Text>
      </View>
    </If>
  );
}

/** A title as [TitleText] shows it, for a screen reader. */
export function spokenTitle(text: string, translation: string): string {
  if (!translation) return text;
  if (titleTranslation() === 'replace') return translation;
  return titleTranslation() === 'translationFirst'
    ? `${translation}, ${text}`
    : `${text}, ${translation}`;
}
