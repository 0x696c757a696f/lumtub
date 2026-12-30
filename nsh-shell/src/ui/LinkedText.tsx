import {computed, Image, openUrl, signal, Text, token} from 'nsh';
import {type ChatPart, LinkedSpans, type TextSpan} from 'lumtub-native';
import {openLink} from '../app/links';
import {rests, tip} from './Tip';
import {type} from './tokens';

/** Opens a link of a text: a YouTube one inside the app, as a pasted link
 * does, any other in the browser. The Rust side only makes http(s) links. */
async function follow(url: string): Promise<void> {
  if (!(await openLink(url))) await openUrl(url);
}

/** An emoji's picture, or its name when the picture is missing. */
function Emoji(props: {span: TextSpan; size: number}) {
  const missing = signal(false);
  return (
    <If when={!missing()} else={props.span.text}>
      <Image
        src={props.span.picture}
        accessibilityLabel={props.span.text}
        tooltip={tip(props.span.text)}
        onMouseEnter={rests}
        onError={() => missing.set(true)}
        style={{
          width: props.size,
          height: props.size,
          verticalAlign: 'middle',
        }}
      />
    </If>
  );
}

/** The content of a `Text`: [text] with its times seeking and its links
 * opening (lib/ui/linked_text.dart `LinkedText`), and [emojis] drawn as
 * pictures. */
export function LinkedText(props: {
  text: string;
  onSeek: (seconds: number) => void;
  emojis?: ChatPart[];
  size?: number;
}) {
  const spans = computed(() =>
    LinkedSpans.split(props.text, props.emojis ?? []),
  );
  // Where the accent would read faint the link is in the text's colour, its
  // line in the accent (lib/ui/link_style.dart).
  const plain = () => token('link-plain') === 1;
  return (
    <Each of={spans()}>
      {span => (
        <If
          when={span().kind !== 'text'}
          else={
            <If when={span().picture} else={span().text}>
              <Emoji span={span()} size={(props.size ?? type.body) * 1.4} />
            </If>
          }
        >
          <Text
            role="link"
            class={plain() ? 'text-foreground' : 'text-primary'}
            style={
              plain()
                ? {
                    textDecorationLine: 'underline',
                    textDecorationColor: String(token('primary')),
                    textDecorationThickness: 1.5,
                  }
                : undefined
            }
            onPress={() =>
              span().kind === 'time'
                ? props.onSeek(span().seconds)
                : void follow(span().text)
            }
          >
            {span().text}
          </Text>
        </If>
      )}
    </Each>
  );
}
