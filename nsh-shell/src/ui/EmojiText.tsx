import {Image, signal} from 'nsh';
import type {ChatPart} from 'lumtub-native';
import {rests, tip} from './Tip';
import {type} from './tokens';

/** One emoji of a text (lib/ui/emoji_text.dart `emojiSpans`): its picture,
 * a little larger than the text, or its name when the picture is missing. */
function EmojiPicture(props: {part: ChatPart; size: number}) {
  const missing = signal(false);
  return (
    <If when={!missing()} else={props.part.text}>
      <Image
        src={props.part.picture}
        accessibilityLabel={props.part.text}
        tooltip={tip(props.part.text)}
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

/** The content of a `Text`: [parts] with each emoji drawn as its picture,
 * 1.4 times the text's size ([size], the body's by default). */
export function EmojiText(props: {parts: ChatPart[]; size?: number}) {
  return (
    <Each of={props.parts}>
      {part => (
        <If when={part().picture} else={part().text}>
          <EmojiPicture part={part()} size={(props.size ?? type.body) * 1.4} />
        </If>
      )}
    </Each>
  );
}
