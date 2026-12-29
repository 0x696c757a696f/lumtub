// What a signed-in YouTube account does on a video: Like and Dislike
// (lib/ui/pages/watch_page.dart `_RatingButtons`) and Save to a YouTube
// playlist (lib/ui/video_card.dart `showSaveToYoutube`).
import {effect, signal, Text} from 'nsh';
import type {RemotePlaylist, VideoSummary} from 'lumtub-native';
import {
  account,
  loadRating,
  rate,
  ratedCount,
  ratingOf,
  ratingOff,
  remotePlaylists,
  saveToPlaylist,
} from '../app/account';
import {tr, trn} from '../app/l10n';
import {say} from '../app/say';
import {
  dismiss,
  Button,
  FillIcon,
  Modal,
  Pressable,
  Prompt,
  slopFor,
  space,
  Spinner,
  StackedAction,
  type,
} from '../ui';
import {SettingRow} from './setting-tiles';

/** Like from a control that has no button of its own to disable: what is
 * needed when signed out or when the uploader turned likes off, else the
 * like (`_countButtons`). */
export function likeFromPlayer(video: VideoSummary): void {
  if (!account().active) say(tr('Sign in to YouTube to {0}', tr('Like')));
  else if (ratingOff(video.id))
    say(tr('The uploader turned off likes and dislikes for this video'));
  else void rate(video, 'like');
}

/** Like or Dislike, with the count the page knows ([count] as text); signed out they say what is needed. */
export function RatingButton(props: {
  video: VideoSummary;
  rating: 'like' | 'dislike';
  count?: number | null;
  note?: string;
  /** An icon over its count, as a phone's row of actions has it. */
  stacked?: boolean;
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
            ? props.rating === 'like'
              ? tr('Remove like')
              : tr('Remove dislike')
            : label(),
      props.note,
    ]
      .filter(line => line)
      .join('\n');
  effect(() => void loadRating(props.video.id));
  const words = () =>
    ratedCount(props.video.id, props.rating, props.count) || label();
  const press = () =>
    signedIn()
      ? void rate(props.video, props.rating)
      : say(tr('Sign in to YouTube to {0}', label()));
  return props.stacked ? (
    <StackedAction
      icon={props.rating === 'like' ? 'thumbsUp' : 'thumbsDown'}
      label={words()}
      tip={tip()}
      selected={selected()}
      fill
      disabled={off()}
      onPress={press}
    />
  ) : (
    <Pressable
      look="tonal"
      accessibilityLabel={tip()}
      tip={tip()}
      disabled={off()}
      hitSlop={{top: slopFor(40), bottom: slopFor(40)}}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingHorizontal: space.md,
        height: 40,
        opacity: off() ? 0.5 : 1,
      }}
      onPress={press}
    >
      <FillIcon
        name={props.rating === 'like' ? 'thumbsUp' : 'thumbsDown'}
        size={20}
        selected={selected()}
        tone={selected() ? 'primary' : 'foreground'}
      />
      <Text
        class={selected() ? 'text-primary' : 'text-foreground'}
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {words()}
      </Text>
    </Pressable>
  );
}

const choosing = signal<VideoSummary | null>(null);
const naming = signal<VideoSummary | null>(null);
const lists = signal<RemotePlaylist[] | undefined>(undefined);

/** Opens the list of the account's YouTube playlists for [video]
 * ([SaveToYouTubeDialogs] shows it). */
export function openSaveToYouTube(video: VideoSummary): void {
  choosing.set(video);
  lists.set(undefined);
  void remotePlaylists().then(found => lists.set(found));
}

/** The button that opens the list of the account's YouTube playlists for [video]. */
export function SaveToYouTube(props: {video: VideoSummary}) {
  return (
    <Button
      label={tr('Save to YouTube playlist')}
      icon="filmReel"
      iconOnly
      variant="ghost"
      onPress={() => openSaveToYouTube(props.video)}
    />
  );
}

/** The dialogs of [SaveToYouTube]: the playlists to pick, and the name of a new private one. */
export function SaveToYouTubeDialogs() {
  const close = () => choosing.set(null);
  return (
    <>
      <Modal
        open={choosing() !== null}
        title={tr('Save to YouTube playlist')}
        onClose={close}
        actions={
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(close)}
          />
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
                    subtitle={trn(list().count, '{0} video', '{0} videos')}
                    onPress={() => {
                      const video = choosing();
                      close();
                      if (video)
                        void saveToPlaylist(video, list().id, list().title);
                    }}
                  />
                )}
              </Each>
              <SettingRow
                icon="plus"
                title={tr('New private playlist…')}
                onPress={() => {
                  naming.set(choosing());
                  close();
                }}
              />
            </>
          )}
        </If>
      </Modal>
      <If when={naming()}>
        {video => (
          <Prompt
            title={tr('New YouTube playlist')}
            label={tr('Playlist name')}
            confirm={tr('Create and save')}
            onDone={name => {
              naming.set(null);
              if (name?.trim()) void saveToPlaylist(video(), undefined, name);
            }}
          />
        )}
      </If>
    </>
  );
}
