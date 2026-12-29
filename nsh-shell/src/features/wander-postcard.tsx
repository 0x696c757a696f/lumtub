import {PictureWarmth} from '../ui/PictureWarmth';
import {Clipboard, Image, signal, Text, View} from 'nsh';
import {Wander, type VideoSummary, type WanderCard} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {playFrom} from '../app/progress';
import {videoOf} from '../app/queue';
import {say} from '../app/say';
import {
  dismiss,
  Button,
  ErrorBanner,
  Icon,
  Modal,
  space,
  TextField,
  tint,
  type,
} from '../ui';
import {Small} from './wander-page';

/** The most characters of the words and of the signature the form takes
 * (`maxLength` 280 and 120). */
const MAX_WORDS = 280;
const MAX_SIGNED = 120;

/** [id]'s picture, a film slate until it is there. */
function Still(props: {id: string; slate: number}) {
  return (
    <View
      class="bg-raised"
      style={{width: '100%', aspectRatio: 16 / 9, overflow: 'hidden'}}
    >
      <View style={{...FILLED, alignItems: 'center', justifyContent: 'center'}}>
        <Icon name="filmSlate" size={props.slate} tone="muted-foreground" />
      </View>
      <Image
        src={`https://i.ytimg.com/vi/${props.id}/mqdefault.jpg`}
        accessible={false}
        style={{...FILLED, objectFit: 'cover'}}
      />
      <PictureWarmth />
    </View>
  );
}
const FILLED = {
  position: 'absolute',
  left: 0,
  top: 0,
  right: 0,
  bottom: 0,
} as const;

/** Which video the postcard is about (`_PostcardVideoStamp`). */
function Stamp(props: {video: {id: string; title: string; channel: string}}) {
  return (
    <View
      class="bg-low border border-border rounded-(--radius)"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.md,
        padding: space.sm,
      }}
    >
      <View class="rounded-sm" style={{width: 88, overflow: 'hidden'}}>
        <Still id={props.video.id} slate={18} />
      </View>
      <View style={{flex: 1, gap: space.xs}}>
        <Text
          class="text-foreground"
          style={{
            fontSize: type.body,
            lineHeight: 20,
            fontWeight: '600',
            numberOfLines: 2,
          }}
        >
          {props.video.title}
        </Text>
        <If when={props.video.channel}>
          {channel => (
            <Text
              class="text-muted-foreground"
              style={{
                fontSize: type.caption,
                lineHeight: 16,
                numberOfLines: 1,
              }}
            >
              {channel()}
            </Text>
          )}
        </If>
      </View>
    </View>
  );
}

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
      as="panel"
      open
      width={528}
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
      <Stamp video={props.video} />
      <View style={{paddingTop: space.lg, gap: space.md}}>
        <TextField
          label={tr('From the moment')}
          icon="clock"
          value={moment()}
          onChange={moment.set}
        />
        <TextField
          label={tr('A few words')}
          value={words()}
          onChange={words.set}
          limit={MAX_WORDS}
          lines={3}
        />
      </View>
      <View style={{paddingVertical: space.xs}}>
        <TextField
          label={tr('Signed (optional)')}
          value={signed()}
          onChange={signed.set}
          limit={MAX_SIGNED}
        />
      </View>
      <View
        class="bg-low border border-border rounded-(--radius)"
        style={{
          flexDirection: 'row',
          gap: space.sm,
          marginTop: space.xs,
          padding: space.md,
        }}
      >
        <View style={{paddingTop: space.xs / 2}}>
          <Icon name="lockSimple" size={16} tone="muted-foreground" />
        </View>
        <View style={{flex: 1}}>
          <Small
            text={tr(
              'The words travel inside the link itself. No server keeps them, and anyone with the link can read them.',
            )}
          />
        </View>
      </View>
      <If when={error()}>
        {text => (
          <View style={{paddingTop: space.md}}>
            <ErrorBanner text={text()} />
          </View>
        )}
      </If>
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
          as="panel"
          open
          width={528}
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
                iconSize={16}
                variant="ghost"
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
    props.onOpen(videoOf(id, title));
  };
  return (
    <Modal
      as="panel"
      open
      width={528}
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
      <View
        class="bg-low border border-border rounded-(--radius-lg)"
        style={{padding: space.lg}}
      >
        <If when={props.card.id}>
          {id => (
            <View
              class="rounded-(--radius-thumbnail)"
              style={{marginBottom: space.lg, overflow: 'hidden'}}
            >
              <Still id={id()} slate={32} />
              <If when={props.card.moment}>
                <View
                  class="rounded-(--radius)"
                  style={{
                    position: 'absolute',
                    end: space.sm,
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
                      lineHeight: 16,
                      fontWeight: '600',
                      fontVariant: ['tabular-nums'],
                    }}
                  >
                    {props.card.moment}
                  </Text>
                </View>
              </If>
            </View>
          )}
        </If>
        <If when={props.card.message}>
          <Text
            class="text-foreground select-text"
            style={{
              fontSize: type.title,
              lineHeight: 24,
              fontStyle: 'italic',
              paddingBottom: space.md,
            }}
          >
            {props.card.message}
          </Text>
        </If>
        <If when={props.card.from}>
          <Text
            class="text-muted-foreground"
            style={{
              fontSize: type.body,
              lineHeight: 20,
              fontWeight: '600',
              textAlign: 'right',
            }}
          >
            {`— ${props.card.from}`}
          </Text>
        </If>
        <View
          class="border-t border-border"
          style={{marginTop: space.md, paddingTop: space.sm}}
        >
          <Small
            text={tr(
              '{0}, from {1}',
              props.card.title || tr('A video'),
              props.card.moment,
            )}
          />
        </View>
      </View>
      <If when={props.card.hidden}>
        <View style={{paddingTop: space.md}}>
          <ErrorBanner
            text={tr(
              'Your block rules or filters hide this video, so it is not played here.',
            )}
          />
        </View>
      </If>
    </Modal>
  );
}
