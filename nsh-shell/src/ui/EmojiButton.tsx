import {Image, type JSX, Scroll, signal, Text, View, type ViewRef} from 'nsh';
import type {ChatEmoji} from 'lumtub-native';
import {tr} from '../app/l10n';
import {Button, type ButtonSize} from './Button';
import {Popover} from './Menu';
import {Pressable} from './Pressable';
import {rests, tip} from './Tip';
import {smoothWheel, space, type} from './tokens';

/** The emoji offered, by group (lib/ui/emoji_picker.dart `emojiGroups`):
 * the ones people use most in comments and chats, drawn by the system's
 * emoji font. */
const GROUPS: Array<[string, string]> = [
  [
    'Smileys',
    '😀😃😄😁😆😅🤣😂🙂🙃😉😊😇🥰😍🤩😘😗😚😙😋😛😜🤪😝🤑🤗🤭🤫🤔🤐🤨😐😑😶😏😒🙄😬😮‍💨🤥😌😔😪🤤😴😷🤒🤕🤢🤮🥵🥶🥴😵🤯🤠🥳😎🤓🧐😕😟🙁😮😯😲😳🥺😦😧😨😰😥😢😭😱😖😣😞😓😩😫🥱😤😡😠🤬😈👿💀💩🤡👻👽🤖',
  ],
  [
    'Gestures',
    '👋🤚🖐✋🖖👌🤌🤏✌🤞🤟🤘🤙👈👉👆👇☝👍👎✊👊🤛🤜👏🙌👐🤲🤝🙏✍💪🦾👀👁👂🧠',
  ],
  [
    'Hearts',
    '❤🧡💛💚💙💜🖤🤍🤎💔❣💕💞💓💗💖💘💝💟💯💢💥💫💦💨🕳💬💭💤✨⭐🌟🔥⚡🎉🎊',
  ],
  [
    'Nature',
    '🐶🐱🐭🐹🐰🦊🐻🐼🐨🐯🦁🐮🐷🐸🐵🙈🙉🙊🐔🐧🐦🐤🦆🦅🦉🐺🐴🦄🐝🦋🐌🐞🐢🐍🐙🐬🐳🐟🌸🌹🌻🌷🌱🌲🍀🍁🌈☀🌙☁❄🌊',
  ],
  [
    'Food',
    '🍎🍊🍋🍌🍉🍇🍓🍒🍑🥭🍍🥥🥝🍅🥑🌶🌽🥕🍞🧀🍳🍔🍟🍕🌭🌮🍜🍣🍱🥟🍚🍙🍰🎂🍩🍪🍫🍬🍭🍿☕🍵🧋🍺🍻🍷🥂',
  ],
  [
    'Activities',
    '⚽🏀🏈⚾🎾🏐🎱🏓🎮🕹🎲🎯🎳🎸🎹🎺🎻🥁🎤🎧🎬🎨📷📺📱💻⌨🎁🏆🥇🥈🥉🚗✈🚀⏰💡📌📎✅❌❓❗⚠➕➖🆗🆒🆕',
  ],
];

/** [group] split into its emoji (`emojiOf`): joined ones (`😮‍💨`) kept
 * whole, older symbols (❤ ☀ ✈) given the emoji form. */
function emojiOf(group: string): string[] {
  const out: string[] = [];
  const points = [...group];
  for (let i = 0; i < points.length; i++) {
    let emoji = points[i];
    while (i + 2 < points.length && points[i + 1] === '‍') {
      emoji += points[i + 1] + points[i + 2];
      i += 2;
    }
    while (i + 1 < points.length && points[i + 1] === '️') {
      emoji += points[++i];
    }
    if (
      points[i].codePointAt(0)! < 0x1f000 &&
      !emoji.includes('️') &&
      !emoji.includes('‍')
    ) {
      emoji += '️';
    }
    out.push(emoji);
  }
  return out;
}

const PICKS = GROUPS.map(([name, group]) => ({name, emoji: emojiOf(group)}));

/** One square to press in the grid. */
function Cell(props: {
  label: string;
  disabled?: boolean;
  onPick: () => void;
  children: JSX.Element;
}) {
  return (
    <Pressable
      look="row"
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPick}
      style={{
        width: 36,
        height: 36,
        alignItems: 'center',
        justifyContent: 'center',
        opacity: props.disabled ? 0.38 : 1,
      }}
    >
      <View
        tooltip={tip(props.label)}
        onMouseEnter={rests}
        style={{
          width: 36,
          height: 36,
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        {props.children}
      </View>
    </Pressable>
  );
}

/** A button opening the emoji (lib/ui/emoji_picker.dart `EmojiButton`),
 * with the channel's own first when a live chat offers them; a picked one
 * goes to [onPick], which puts it where the field's cursor is. */
export function EmojiButton(props: {
  onPick: (text: string) => void;
  channel?: ChatEmoji[];
  size?: ButtonSize;
}) {
  const open = signal(false);
  let anchor: ViewRef | undefined;
  const pick = (text: string) => {
    // Stays open, for picking several.
    props.onPick(text);
  };
  const heading = (name: string) => (
    <Text
      class="text-muted-foreground"
      style={{
        fontSize: type.caption,
        paddingHorizontal: space.sm,
        paddingTop: space.sm,
        paddingBottom: space.xs,
      }}
    >
      {name}
    </Text>
  );
  const row = {flexDirection: 'row', flexWrap: 'wrap'} as const;
  return (
    <View ref={r => (anchor = r)}>
      <Button
        label={tr('Emoji')}
        icon="smiley"
        iconOnly
        variant="ghost"
        size={props.size ?? 'sm'}
        onPress={() => open.set(!open())}
      />
      <Popover
        open={open()}
        anchor={anchor}
        align="end"
        offset={4}
        onOpenChange={e => open.set(e.open)}
      >
        <Scroll smoothWheel={smoothWheel()} style={{width: 340, height: 300}}>
          <If when={(props.channel ?? []).length > 0}>
            {heading(tr("Channel's emoji"))}
            <View style={row}>
              <Each of={props.channel ?? []}>
                {e => (
                  <Cell
                    label={
                      e().locked
                        ? tr('{0} (for members)', e().shortcut)
                        : e().shortcut
                    }
                    disabled={e().locked}
                    onPick={() => pick(e().shortcut)}
                  >
                    <Image
                      src={e().url}
                      accessibilityLabel={e().shortcut}
                      style={{width: 24, height: 24}}
                    />
                  </Cell>
                )}
              </Each>
            </View>
          </If>
          <Each of={PICKS}>
            {group => (
              <View>
                {heading(tr(group().name))}
                <View style={row}>
                  <Each of={group().emoji}>
                    {emoji => (
                      <Cell label={emoji()} onPick={() => pick(emoji())}>
                        <Text style={{fontSize: 20}}>{emoji()}</Text>
                      </Cell>
                    )}
                  </Each>
                </View>
              </View>
            )}
          </Each>
        </Scroll>
      </Popover>
    </View>
  );
}
