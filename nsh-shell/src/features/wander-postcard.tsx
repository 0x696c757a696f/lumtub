import {Clipboard, Image, signal, Text, View} from 'nsh';
import {Wander, type VideoSummary, type WanderCard} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {playFrom} from '../app/progress';
import {say} from '../app/say';
import {
  dismiss,
  Button,
  Icon,
  Modal,
  space,
  TextField,
  tint,
  type,
} from '../ui';

/** The width of the postcard's picture, in points. */
const PICTURE_WIDTH = 440;

/** The most characters of the words and of the signature the form takes
 * (`maxLength` 280 and 120). */
const MAX_WORDS = 280;
const MAX_SIGNED = 120;

/** Writes a postcard for [video] (lib/ui/wander/wander_postcard.dart
 * `writePostcard`): a moment, a few words and an optional signature, all
 * carried inside the link that is copied. Nothing is sent anywhere. */
export function PostcardWriter(props: {
  video: {id: string; title: string; channel: string};
  onClose: () => void;
}) {
  const moment = signal(Wander.moment(0));
  const words = signal('');
  const signed = signal('');
  const error = signal('');
  const make = async () => {
    try {
      const link = Wander.makePostcard(
        props.video.id,
        props.video.title,
        moment(),
        words(),
        signed(),
      );
      await Clipboard.writeText(link);
      props.onClose();
      say(tr('Postcard link copied. Send it to whoever you like.'));
    } catch (e) {
      error.set(
        String(e).includes('write the moment')
          ? tr('Write the moment as minutes:seconds, for example 1:23.')
          : tr('The postcard could not be made.'),
      );
    }
  };
  return (
    <Modal
      open
      width={480}
      title={tr('Write a postcard')}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
          <Button
            label={tr('Copy the link')}
            icon="link"
            variant="primary"
            onPress={() => void make()}
          />
        </>
      }
    >
      <View style={{gap: space.md, alignItems: 'stretch'}}>
        <View
          class="bg-card border border-border rounded-(--radius)"
          style={{flexDirection: 'row', gap: space.md, padding: space.sm}}
        >
          <Image
            src={`https://i.ytimg.com/vi/${props.video.id}/mqdefault.jpg`}
            accessible={false}
            class="bg-muted rounded-(--radius-thumbnail)"
            style={{width: 88, aspectRatio: 16 / 9, objectFit: 'cover'}}
          />
          <View style={{flex: 1, gap: space.xs}}>
            <Text
              class="text-foreground"
              style={{fontSize: type.body, fontWeight: '600'}}
            >
              {props.video.title}
            </Text>
            <If when={props.video.channel}>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {props.video.channel}
              </Text>
            </If>
          </View>
        </View>
        <TextField
          label={tr('From the moment')}
          value={moment()}
          onChange={moment.set}
          error={error()}
        />
        <TextField
          label={tr('A few words')}
          value={words()}
          onChange={v => words.set(v.slice(0, MAX_WORDS))}
          lines={3}
        />
        <TextField
          label={tr('Signed (optional)')}
          value={signed()}
          onChange={v => signed.set(v.slice(0, MAX_SIGNED))}
        />
        <View
          class="bg-card border border-border rounded-(--radius)"
          style={{flexDirection: 'row', gap: space.sm, padding: space.md}}
        >
          <Icon name="lockSimple" size={16} tone="muted-foreground" />
          <Text
            class="text-muted-foreground"
            style={{flex: 1, fontSize: type.caption}}
          >
            {tr(
              'The words travel inside the link itself. No server keeps them, and anyone with the link can read them.',
            )}
          </Text>
        </View>
      </View>
    </Modal>
  );
}

/** Opens a postcard someone sent (lib/ui/wander/wander_postcard.dart
 * `openPostcardLink`): the link is pasted and read, its words are shown as
 * plain text, and the video plays only when asked. */
export function PostcardOpener(props: {
  onClose: () => void;
  onOpen: (video: VideoSummary) => void;
}) {
  const link = signal('');
  const error = signal('');
  const card = signal<WanderCard | undefined>(undefined);
  const paste = async () => {
    const text = (await Clipboard.readText().catch(() => '')).trim();
    if (!text) return;
    link.set(text);
    error.set('');
  };
  const read = async () => {
    try {
      card.set(await Wander.postcard(link()));
    } catch (e) {
      error.set(trMessage(e));
    }
  };
  return (
    <If
      when={card()}
      else={
        <Modal
          open
          width={480}
          title={tr('Open a postcard')}
          onClose={props.onClose}
          actions={
            <>
              <Button
                label={tr('Cancel')}
                variant="ghost"
                onPress={() => dismiss(props.onClose)}
              />
              <Button
                label={tr('Open')}
                variant="primary"
                onPress={() => void read()}
              />
            </>
          }
        >
          <View style={{gap: space.sm, alignItems: 'stretch'}}>
            <TextField
              label={tr('Postcard link')}
              placeholder="https://lumtub.app/postcard/#…"
              value={link()}
              onChange={link.set}
              onSubmit={() => void read()}
              error={error()}
              autoFocus
            />
            <View style={{alignItems: 'flex-start'}}>
              <Button
                label={tr('Paste')}
                icon="copy"
                variant="ghost"
                size="sm"
                onPress={() => void paste()}
              />
            </View>
          </View>
        </Modal>
      }
    >
      {shown => <Postcard card={shown()} {...props} />}
    </If>
  );
}

/** The postcard (`_PostcardDialog`): the picture with its moment, the
 * words, who signed it, and Play from there unless the block rules or
 * filters hide the video. */
function Postcard(props: {
  card: WanderCard;
  onClose: () => void;
  onOpen: (video: VideoSummary) => void;
}) {
  const play = () => {
    const {id, title, seconds} = props.card;
    props.onClose();
    playFrom(id, seconds);
    props.onOpen({
      id,
      kind: 'video',
      members: false,
      title: title || id,
      channel: '',
      channelId: '',
      seconds: undefined,
      views: undefined,
      live: false,
      length: '',
      count: '',
      thumbnail: `https://i.ytimg.com/vi/${id}/mqdefault.jpg`,
    });
  };
  return (
    <Modal
      open
      width={480}
      title={tr('A postcard')}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
          <If when={!props.card.hidden}>
            <Button
              label={tr('Play from {0}', props.card.moment)}
              icon="playCircle"
              variant="primary"
              onPress={play}
            />
          </If>
        </>
      }
    >
      <View style={{gap: space.md}}>
        <View
          class="bg-card border border-border rounded-(--radius-lg)"
          style={{padding: space.lg, gap: space.md}}
        >
          <If when={props.card.id}>
            <View
              class="bg-muted rounded-(--radius-thumbnail)"
              style={{
                width: '100%',
                maxWidth: PICTURE_WIDTH,
                aspectRatio: 16 / 9,
                overflow: 'hidden',
              }}
            >
              <Image
                src={`https://i.ytimg.com/vi/${props.card.id}/mqdefault.jpg`}
                accessible={false}
                style={{width: '100%', height: '100%', objectFit: 'cover'}}
              />
              <If when={props.card.moment}>
                <View
                  class="rounded-(--radius)"
                  style={{
                    position: 'absolute',
                    right: space.sm,
                    bottom: space.sm,
                    backgroundColor: tint('video', 0.8),
                    paddingHorizontal: space.sm,
                    paddingVertical: space.xs,
                  }}
                >
                  <Text
                    style={{
                      color: tint('on-video'),
                      fontSize: type.caption,
                      fontVariant: ['tabular-nums'],
                    }}
                  >
                    {props.card.moment}
                  </Text>
                </View>
              </If>
            </View>
          </If>
          <If when={props.card.message}>
            <Text
              class="text-foreground select-text"
              style={{fontSize: type.title, fontStyle: 'italic'}}
            >
              {props.card.message}
            </Text>
          </If>
          <If when={props.card.from}>
            <Text
              class="text-muted-foreground"
              style={{
                fontSize: type.body,
                fontWeight: '600',
                textAlign: 'right',
              }}
            >
              {`— ${props.card.from}`}
            </Text>
          </If>
          <View class="border-t border-border" style={{paddingTop: space.sm}}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {tr(
                '{0}, from {1}',
                props.card.title || tr('A video'),
                props.card.moment,
              )}
            </Text>
          </View>
        </View>
        <If when={props.card.hidden}>
          <View
            role="alert"
            style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
          >
            <Icon name="warningCircle" size={18} tone="destructive" />
            <Text
              class="text-destructive"
              style={{flex: 1, fontSize: type.caption}}
            >
              {tr(
                'Your block rules or filters hide this video, so it is not played here.',
              )}
            </Text>
          </View>
        </If>
      </View>
    </Modal>
  );
}
