import {
  cleanup,
  effect,
  Image,
  type InputRef,
  type JSX,
  keyboardFrame,
  List,
  openUrl,
  resource,
  Scroll,
  type ListRef,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {Account, type ChatLine} from 'lumtub-native';
import type {ChatFeed, Pinned} from '../app/chat';
import {clock} from '../app/clock';
import {watchFoot} from '../app/stage';
import {account} from '../app/account';
import {language, tr, trMessage} from '../app/l10n';
import {
  CHAT_VIEWS,
  chatView,
  superChatHighlights,
  useChoice,
  useSwitch,
} from '../app/preferences';
import {
  Avatar,
  Button,
  Choice,
  EmojiButton,
  EmojiText,
  Icon,
  type IconName,
  Modal,
  Pressable,
  ProgressBar,
  space,
  SkeletonRows,
  Spinner,
  TextInput,
  type,
  slopFor,
  smoothWheel,
} from '../ui';
import {openChannel} from './channel';
import {
  ChatTranslation,
  chatMessageAsked,
  ImmersiveSwitch,
} from './translatable';
import {sideScrolled} from '../app/wheel-back';

/** Scrolled up further than this from the newest message, a live chat
 * holds still (`LiveChatListState._scrolled`). */
const AWAY = 48;
/** How often pinned Super Chats past their time are dropped. */
const PINNED_TICK = 15_000;
/** The author's picture, in points. */
const AVATAR = 24;
/** A paid sticker's picture, in points. */
const STICKER = 56;

/** The height of a list inside a page that scrolls (watch_page.dart
 * `shrinkWrap`). */
export const TALL_LIST = 320;

/** The live chat or chat replay beside the video (watch_page.dart
 * `_ReplayChatPanel`): which messages show, who may write, and the
 * messages, a replay's pressed to seek there. */
export function ChatPanel(props: {
  feed: ChatFeed;
  video: string;
  live: boolean;
  header?: JSX.Element;
  /** The header is as tall as a page (the video's details): it scrolls, and
   * a live chat keeps a height of its own under it. */
  tall?: boolean;
  onSeek: (seconds: number) => void;
}) {
  const f = props.feed;
  const offered = () => f.views() || f.loading() || f.messages().length === 0;
  const views = () =>
    CHAT_VIEWS.map(v => ({
      value: v.id,
      title:
        v.id === chatView() && !offered()
          ? tr('{0} (not offered here)', tr(v.name))
          : tr(v.name),
      detail: tr(v.detail),
    }));
  const pinned = () => f.ticker();
  /** The chat's last change of mode and who may write (`ChatModeStrip`). */
  const modes = () =>
    [
      {icon: 'hourglassMedium' as const, text: f.mode()},
      {icon: 'lock' as const, text: f.restricted()},
    ].filter(line => line.text);
  const top = (
    <View>
      {props.header}
      <View
        style={{
          paddingHorizontal: space.lg,
          paddingTop: space.sm,
          gap: space.sm,
        }}
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Text
            role="header"
            class="text-foreground"
            style={{
              fontSize: type.title,
              fontWeight: '600',
              numberOfLines: 1,
              flexShrink: 1,
            }}
          >
            {props.live ? tr('Chat') : tr('Chat replay')}
          </Text>
          <View style={{flex: 1, flexDirection: 'row'}}>
            <Choice
              label={tr('Which messages show')}
              items={views()}
              value={chatView()}
              onChange={v => useChoice(chatView, CHAT_VIEWS, v)}
            />
          </View>
          <If when={f.messages().some(m => m.color != null) || pinned().length}>
            <Button
              label={
                superChatHighlights()
                  ? tr('Super Chats in color and pinned on top: on')
                  : tr('Super Chats in color and pinned on top: off')
              }
              icon="handHeart"
              iconOnly
              variant="ghost"
              size="sm"
              fill={superChatHighlights()}
              active={superChatHighlights()}
              onPress={() =>
                useSwitch(superChatHighlights, !superChatHighlights())
              }
            />
          </If>
          <ImmersiveSwitch />
        </View>
        <If when={props.live && pinned().length > 0}>
          <SuperChatStrip pinned={f.ticker()} />
        </If>
        <If when={modes().length > 0}>
          <View
            class="bg-raised rounded-(--radius)"
            style={{
              gap: space.xs,
              paddingHorizontal: space.md,
              paddingVertical: space.sm,
            }}
          >
            <Each of={modes()}>
              {line => (
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.sm,
                  }}
                >
                  <Icon name={line().icon} size={16} tone="muted-foreground" />
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.body, flex: 1}}
                  >
                    {line().text}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </If>
        <If when={f.loading()}>
          <SkeletonRows rows={5} avatar={AVATAR} />
        </If>
        <If when={f.more()}>
          <ProgressBar value={0} indeterminate label={tr('Loading…')} />
        </If>
        <If when={f.error()}>
          <View role="alert" style={{gap: space.sm, alignItems: 'flex-start'}}>
            <Text class="text-destructive" style={{fontSize: type.body}}>
              {tr(
                props.live
                  ? "Couldn't load the chat: {0}"
                  : "Couldn't load chat replay: {0}",
                f.error() ?? '',
              )}
            </Text>
            <Button
              label={tr('Retry')}
              icon="arrowClockwise"
              variant="secondary"
              size="sm"
              onPress={f.retry}
            />
          </View>
        </If>
        <If when={!f.loading() && !f.error() && f.messages().length === 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, paddingVertical: space.sm}}
          >
            {tr(
              props.live
                ? 'This live stream has no public chat'
                : 'This live replay has no public chat replay',
            )}
          </Text>
        </If>
      </View>
    </View>
  );
  const row = (line: () => ChatLine) => (
    <ChatRow line={line()} onSeek={props.live ? undefined : props.onSeek} />
  );
  return (
    <If
      when={props.live}
      else={
        <List
          smoothWheel={smoothWheel()}
          each={f.messages()}
          keyExtractor={m => m.id}
          header={top}
          style={{flex: 1}}
          contentStyle={{paddingBottom: space.lg + watchFoot()}}
        >
          {row}
        </List>
      }
    >
      <If
        when={props.tall}
        else={
          <View style={{flex: 1}}>
            {top}
            <LiveList messages={f.messages()}>{row}</LiveList>
            {/* Over the keyboard, or else the gesture bar. */}
            <View
              style={{
                paddingBottom: 'env(keyboard-inset-height)',
                marginBottom: keyboardFrame().height > 0 ? 0 : watchFoot(),
              }}
            >
              <ChatInput video={props.video} />
            </View>
          </View>
        }
      >
        <Scroll smoothWheel={smoothWheel()} style={{flex: 1}}>
          {top}
          <View style={{height: TALL_LIST}}>
            <LiveList messages={f.messages()}>{row}</LiveList>
          </View>
          <ChatInput video={props.video} />
        </Scroll>
      </If>
    </If>
  );
}

/** A live chat, newest at the bottom, following new messages; scrolled
 * up to read, it holds still and offers the new ones behind a button
 * (lib/ui/live_chat_list.dart). */
function LiveList(props: {
  messages: ChatLine[];
  children: (line: () => ChatLine) => JSX.Element;
}) {
  let list: ListRef | undefined;
  /** The newest message shown while scrolled up; empty while following. */
  const held = signal('');
  const shown = () => {
    if (!held()) return props.messages;
    const at = props.messages.findLastIndex(m => m.id === held());
    return at < 0 ? props.messages : props.messages.slice(0, at + 1);
  };
  const waiting = () => props.messages.length - shown().length;
  effect(() => {
    if (props.messages.length > 0 && !untracked(held)) list?.scrollToEnd();
  });
  return (
    <View style={{flex: 1}}>
      <List
        smoothWheel={smoothWheel()}
        ref={node => (list = node)}
        each={shown()}
        keyExtractor={m => m.id}
        initialScrollAtEnd
        // A few messages stand above the input, not at the top.
        alignment="bottom"
        style={{flex: 1}}
        onScroll={e => {
          const away = e.contentSize.height - e.offset.y - e.size.height > AWAY;
          if (away && !held()) held.set(props.messages.at(-1)?.id ?? '');
          else if (!away && held()) held.set('');
        }}
      >
        {line => props.children(line)}
      </List>
      <If when={held()}>
        <View
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            bottom: space.sm,
            alignItems: 'center',
          }}
        >
          <Button
            label={
              waiting() > 0
                ? tr('{0} new messages', waiting())
                : tr('Back to the latest')
            }
            icon="caretDown"
            variant="secondary"
            size="sm"
            onPress={() => (held.set(''), list?.scrollToEnd({animated: true}))}
          />
        </View>
      </If>
    </View>
  );
}

/** Each kind's mark before the author (`ChatMessageRow`). */
const KIND_ICONS: Record<string, IconName> = {
  paidMessage: 'handHeart',
  paidSticker: 'smileySticker',
  membership: 'medal',
};

/** [argb] as a CSS colour. */
function css(argb: number): string {
  return `#${(argb & 0xffffff).toString(16).padStart(6, '0')}`;
}

/** One message: the author's picture and name, which open their channel,
 * a Super Chat in its tier's colour, and where a replay's was written. */
function ChatRow(props: {line: ChatLine; onSeek?: (seconds: number) => void}) {
  const l = () => props.line;
  const tier = () =>
    l().color == null || !superChatHighlights() ? undefined : css(l().color!);
  const name = () =>
    l().author ||
    (l().kind === 'mode' ? tr('Chat mode') : tr('System message'));
  const author = () =>
    l().authorId.startsWith('UC')
      ? {
          id: l().authorId,
          name: l().author.replace(/^@/, ''),
          avatar: l().avatar,
          subscribers: '',
        }
      : undefined;
  // By id, read anew: the list gives this cell other lines.
  const asked = () => chatMessageAsked(l().id)();
  const flip = () => chatMessageAsked(l().id).set(!asked());
  const seek = () => {
    if (props.onSeek && l().offsetMs != null)
      props.onSeek(l().offsetMs! / 1000);
  };
  /** The pointer or the keyboard has been on the line: only then is its
   * button built, as a live chat has hundreds of lines. */
  const visited = signal(false);
  return (
    <View
      class="group"
      onMouseEnter={() => visited.set(true)}
      onFocusIn={() => visited.set(true)}
    >
      <Pressable
        look="row"
        accessibilityLabel={`${name()}: ${l().text || l().amount}`}
        onPress={seek}
        disabled={!props.onSeek || l().offsetMs == null}
        style={{
          flexDirection: 'row',
          gap: space.sm,
          marginHorizontal: space.md,
          paddingHorizontal: space.xs,
          paddingVertical: space.sm,
          ...(tier()
            ? {
                backgroundColor: `${tier()}1f`,
                borderLeftWidth: 3,
                borderLeftColor: tier(),
              }
            : {}),
        }}
      >
        <If
          when={l().kind === 'system' || l().kind === 'mode'}
          else={
            <Pressable
              look="round"
              accessibilityLabel={name()}
              disabled={!author()}
              onPress={() => author() && openChannel(author()!)}
              hitSlop={slopFor(AVATAR)}
              style={{width: AVATAR, height: AVATAR}}
            >
              <Avatar
                channel={{name: name().replace(/^@/, ''), avatar: l().avatar}}
                size={AVATAR}
              />
            </Pressable>
          }
        >
          {/* As wide as a picture, so the lines start under the others'. */}
          <View style={{width: AVATAR, alignItems: 'center'}}>
            <Icon
              name={l().kind === 'mode' ? 'hourglassMedium' : 'info'}
              size={20}
              tone="muted-foreground"
            />
          </View>
        </If>
        <View style={{flex: 1, gap: space.xs}}>
          <View
            style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}
          >
            <If when={KIND_ICONS[l().kind]}>
              <Icon
                name={KIND_ICONS[l().kind]!}
                size={14}
                fill={l().kind === 'paidMessage'}
                tone="muted-foreground"
                color={tier()}
              />
            </If>
            {/* The picture beside it is the one a screen reader presses. */}
            <View
              onPress={author() && (() => openChannel(author()!))}
              accessible={false}
              style={{flexShrink: 1, cursor: author() ? 'pointer' : 'default'}}
            >
              <Text
                class="text-foreground"
                style={{
                  fontSize: type.body,
                  fontWeight: '600',
                  numberOfLines: 1,
                }}
              >
                {name()}
              </Text>
            </View>
            <View style={{flex: 1}} />
            <If when={l().amount}>
              <Text
                class={tier() ? undefined : 'text-primary'}
                style={{
                  fontSize: type.caption,
                  fontWeight: '700',
                  ...(tier()
                    ? {
                        backgroundColor: tier(),
                        color: onTier(l().color!),
                        borderRadius: 6,
                        paddingHorizontal: 6,
                      }
                    : {}),
                }}
              >
                {l().amount}
              </Text>
            </If>
            <If when={l().offsetMs != null}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption, fontVariant: ['tabular-nums']}}
              >
                {clock(l().offsetMs! / 1000)}
              </Text>
            </If>
          </View>
          <If when={l().text}>
            <View onLongPress={flip}>
              <ChatTranslation
                id={l().id}
                text={l().text}
                render={(text, look) => (
                  <Text
                    class={`${look || 'text-foreground'} select-text`}
                    style={{fontSize: type.body}}
                  >
                    <If
                      when={text === l().text && l().parts.length > 0}
                      else={text}
                    >
                      <EmojiText parts={l().parts} />
                    </If>
                  </Text>
                )}
              />
            </View>
          </If>
          <If when={l().sticker}>
            <Image
              src={l().sticker}
              accessible={false}
              style={{height: STICKER, width: STICKER, objectFit: 'contain'}}
            />
          </If>
        </View>
        <If when={visited() && l().text.trim()}>
          <View
            class="opacity-0 group-hover:opacity-100 focus-within:opacity-100"
            style={{position: 'absolute', top: space.xs, right: space.xs}}
          >
            <Button
              label={asked() ? tr('Show original') : tr('Translation')}
              icon="translate"
              iconOnly
              variant="secondary"
              size="sm"
              onPress={flip}
            />
          </View>
        </If>
      </Pressable>
    </View>
  );
}

/** The recent Super Chats of a live chat in a row over it: each stays as
 * long as its amount buys; one pressed shows in full
 * (`SuperChatStrip`). */
function SuperChatStrip(props: {pinned: Pinned[]}) {
  const now = signal(Date.now());
  const open = signal<ChatLine | undefined>(undefined);
  effect(() => {
    // Ones whose time ran out leave even when the chat is quiet.
    const timer = setInterval(() => now.set(Date.now()), PINNED_TICK);
    cleanup(() => clearInterval(timer));
  });
  const items = () =>
    superChatHighlights()
      ? props.pinned.filter(p => p.until > now() && p.line.color != null)
      : [];
  return (
    <If when={items().length > 0}>
      <Scroll
        horizontal
        scrollbar={false}
        onScroll={sideScrolled}
        style={{height: 32}}
      >
        <View style={{flexDirection: 'row', gap: 6}}>
          <Each of={items()}>
            {item => (
              <Pressable
                look="plain"
                accessibilityLabel={`${item().line.author}: ${item().line.amount}`}
                onPress={() => open.set(item().line)}
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: 6,
                  borderRadius: 16,
                  paddingVertical: 4,
                  paddingLeft: 4,
                  paddingRight: 10,
                  backgroundColor: css(item().line.color!),
                }}
              >
                <Avatar
                  channel={{
                    name: item().line.author.replace(/^@/, ''),
                    avatar: item().line.avatar,
                  }}
                  size={AVATAR}
                />
                <Text
                  style={{
                    fontSize: type.caption,
                    fontWeight: '700',
                    color: onTier(item().line.color!),
                  }}
                >
                  {item().line.amount}
                </Text>
              </Pressable>
            )}
          </Each>
        </View>
      </Scroll>
      <Modal
        open={open() != null}
        title={open()?.author ?? ''}
        width={360}
        onClose={() => open.set(undefined)}
      >
        <If when={open()}>{line => <ChatRow line={line()} />}</If>
      </Modal>
    </If>
  );
}

/** Black on a light tier, white on a dark one (`_onTier`). */
function onTier(argb: number): string {
  const channel = (shift: number) => {
    const c = ((argb >> shift) & 0xff) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) > 0.4
    ? '#000000'
    : '#ffffff';
}

/** The box for writing in the live chat of [props.video] as the browser
 * sign-in; it says why when this account cannot write there
 * (lib/ui/live_chat_input.dart `LiveChatInput`). */
function ChatInput(props: {video: string}) {
  const text = signal('');
  const sending = signal(false);
  const error = signal('');
  // Opened again when the sign-in changes (`webSignIns`) or Retry is pressed.
  const tries = signal(0);
  const box = resource(
    () =>
      `${props.video} ${account().webSignIns} ${account().webSignedIn} ${language()} ${tries()}`,
    async () => {
      try {
        return await Account.chatBox(props.video, language());
      } catch {
        return {params: null, closed: "Couldn't open the chat box", emojis: []};
      }
    },
  );
  let field: InputRef | undefined;
  const put = (picked: string) => {
    if (field) field.insertText(picked);
    else text.set(text() + picked);
    field?.focus();
  };
  const send = async (params: string) => {
    const value = text().trim();
    if (!value || sending()) return;
    sending.set(true);
    error.set('');
    try {
      await Account.chatSend(params, value);
      text.set('');
    } catch (failure) {
      error.set(
        trMessage(
          failure instanceof Error
            ? failure
            : tr("Couldn't send. Check the network or proxy"),
        ),
      );
    }
    sending.set(false);
    field?.focus();
  };
  return (
    <View
      testID="chat-input"
      style={{paddingHorizontal: space.lg, paddingVertical: space.sm}}
    >
      <If when={box()} else={<Spinner label={tr('Loading…')} size={16} />}>
        {open => (
          <If
            when={open().params}
            else={
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                }}
              >
                <Icon name="lockSimple" size={16} tone="muted-foreground" />
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption, flex: 1}}
                >
                  {trMessage(open().closed ?? '')}
                </Text>
                <Button
                  label={tr('Retry')}
                  icon="arrowClockwise"
                  iconOnly
                  variant="ghost"
                  size="sm"
                  onPress={() => tries.set(tries() + 1)}
                />
              </View>
            }
          >
            {params => (
              <View style={{gap: space.xs}}>
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.xs,
                  }}
                >
                  <TextInput
                    ref={r => (field = r)}
                    value={text()}
                    placeholder={tr('Say something in the chat')}
                    accessibilityLabel={tr('Say something in the chat')}
                    disabled={sending()}
                    maxLength={200}
                    onChange={e => text.set(e.value)}
                    onSubmit={() => void send(params())}
                    style={{flex: 1}}
                  />
                  <EmojiButton onPick={put} channel={open().emojis} />
                  <Button
                    label={tr(
                      'Super Chat: pay and send on YouTube in your browser',
                    )}
                    icon="handHeart"
                    iconOnly
                    variant="ghost"
                    size="sm"
                    onPress={() =>
                      void openUrl(
                        `https://www.youtube.com/live_chat?is_popout=1&v=${props.video}`,
                      )
                    }
                  />
                  <Button
                    label={tr('Send')}
                    icon="paperPlaneRight"
                    iconOnly
                    variant="secondary"
                    size="sm"
                    busy={sending()}
                    disabled={sending()}
                    onPress={() => void send(params())}
                  />
                </View>
                <If when={error()}>
                  <Text
                    role="status"
                    class="text-destructive"
                    style={{fontSize: type.caption}}
                  >
                    {error()}
                  </Text>
                </If>
              </View>
            )}
          </If>
        )}
      </If>
    </View>
  );
}
