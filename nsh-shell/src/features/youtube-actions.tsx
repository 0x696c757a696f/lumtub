// What a signed-in YouTube account does on a video: Like and Dislike
// (lib/ui/pages/watch_page.dart `_RatingButtons`) and Save to a YouTube
// playlist (lib/ui/video_card.dart `showSaveToYoutube`).
import {effect, signal, Text, View} from 'nsh';
import {Button as BaseButton, Input} from 'nsh/base';
import type {RemotePlaylist, VideoSummary} from 'lumtub-native';
import {
  account,
  loadRating,
  rate,
  ratingOf,
  ratingOff,
  remotePlaylists,
  saveToPlaylist,
} from '../app/account';
import {tr} from '../app/l10n';
import {say} from '../app/say';
import {Button, Icon, Modal, Spinner, space, type} from '../ui';
import {SettingRow} from './settings';

const FIELD =
  'bg-card border border-input rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring';

/** Like or Dislike, with the count the page knows ([count] as text); signed out they say what is needed. */
export function RatingButton(props: {
  video: VideoSummary;
  rating: 'like' | 'dislike';
  count?: string | null;
  note?: string;
}) {
  const label = () => (props.rating === 'like' ? tr('Like') : tr('Dislike'));
  const signedIn = () => account().active;
  const selected = () =>
    signedIn() && ratingOf(props.video.id) === props.rating;
  const off = () => signedIn() && ratingOff(props.video.id);
  const tip = () =>
    [
      !signedIn()
        ? tr('Sign in to YouTube to {0}', label())
        : off()
          ? tr('The uploader turned off likes and dislikes for this video')
          : selected()
            ? tr('Cancel {0}', label())
            : label(),
      props.note,
    ]
      .filter(line => line)
      .join('\n');
  effect(() => void loadRating(props.video.id));
  return (
    <BaseButton
      accessibilityLabel={tip()}
      tooltip={tip()}
      disabled={off()}
      class="bg-muted hover:bg-accent rounded-full focus-visible:ring-2 focus-visible:ring-ring"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.xs,
        paddingHorizontal: space.md,
        height: 32,
        opacity: off() ? 0.5 : 1,
      }}
      onPress={() =>
        signedIn()
          ? void rate(props.video, props.rating)
          : say(tr('Sign in to YouTube to {0}', label()))
      }
    >
      <Icon
        name={props.rating === 'like' ? 'thumbsUp' : 'thumbsDown'}
        size={16}
        tone={selected() ? 'primary' : 'foreground'}
      />
      <Text
        class={selected() ? 'text-primary' : 'text-foreground'}
        style={{fontSize: type.body}}
      >
        {props.count ? props.count : label()}
      </Text>
    </BaseButton>
  );
}

const choosing = signal<VideoSummary | null>(null);
const naming = signal<VideoSummary | null>(null);
const lists = signal<RemotePlaylist[] | undefined>(undefined);
const title = signal('');

/** The button that opens the list of the account's YouTube playlists for [video]. */
export function SaveToYouTube(props: {video: VideoSummary}) {
  return (
    <Button
      label={tr('Save to YouTube playlist')}
      icon="filmReel"
      iconOnly
      variant="ghost"
      onPress={() => {
        choosing.set(props.video);
        lists.set(undefined);
        void remotePlaylists().then(found => lists.set(found));
      }}
    />
  );
}

/** The dialogs of [SaveToYouTube]: the playlists to pick, and the name of a new private one. */
export function SaveToYouTubeDialogs() {
  const close = () => choosing.set(null);
  const create = () => {
    const video = naming();
    const name = title().trim();
    naming.set(null);
    if (video && name) void saveToPlaylist(video, undefined, name);
  };
  return (
    <>
      <Modal
        open={choosing() !== null}
        title={tr('Save to YouTube playlist')}
        onClose={close}
        actions={
          <Button label={tr('Cancel')} variant="ghost" onPress={close} />
        }
      >
        <If when={lists()} else={<Spinner label={tr('Loading…')} />}>
          {found => (
            <>
              <Each of={found()}>
                {list => (
                  <SettingRow
                    icon="playlist"
                    title={list().title}
                    subtitle={tr('{0} videos', list().count)}
                    onPress={() => {
                      const video = choosing();
                      close();
                      if (video) void saveToPlaylist(video, list().id);
                    }}
                  />
                )}
              </Each>
              <SettingRow
                icon="plus"
                title={tr('New private playlist…')}
                onPress={() => {
                  title.set('');
                  naming.set(choosing());
                  close();
                }}
              />
            </>
          )}
        </If>
      </Modal>
      <Modal
        open={naming() !== null}
        title={tr('New YouTube playlist')}
        onClose={() => naming.set(null)}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => naming.set(null)}
            />
            <Button
              label={tr('Create and save')}
              variant="primary"
              disabled={!title().trim()}
              onPress={create}
            />
          </>
        }
      >
        <View>
          <Input
            value={title()}
            placeholder={tr('Playlist name')}
            accessibilityLabel={tr('Playlist name')}
            autoFocus
            onChange={e => title.set(e.value)}
            onSubmit={create}
            class={FIELD}
            style={{
              height: 32,
              paddingHorizontal: space.sm,
              fontSize: type.body,
            }}
          />
        </View>
      </Modal>
    </>
  );
}
