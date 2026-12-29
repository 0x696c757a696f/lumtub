// A video's context menu (lib/ui/video_card.dart `showVideoMenu`).
import {openUrl} from 'nsh';
import {type VideoSummary, YouTube} from 'lumtub-native';
import {account} from '../app/account';
import {language, tr} from '../app/l10n';
import {contains, FAVORITES, saveLater, WATCH_LATER} from '../app/playlists';
import {queueLast, queueNext} from '../app/queue';
import {say} from '../app/say';
import {LineMenuItem, MenuSeparator} from '../ui';
import type {CardActions} from '../ui/VideoMenu';
import {openChannel} from './channel';
import {DownloadItems} from './download-dialog';
import {BlockItem} from './filters';
import {favorite, openAddToPlaylist} from './playlists';
import {copy, watchUrl} from './watch-details';
import {openSaveToYouTube} from './youtube-actions';

/** Opens [video]'s channel, looking the video up where the listing named
 * none (`openChannelOf`). */
export async function viewChannel(video: VideoSummary): Promise<void> {
  let found = video.channelId
    ? {
        id: video.channelId,
        name: video.channel,
        avatar: '',
        subscribers: '',
      }
    : undefined;
  if (!found) {
    try {
      found =
        (await YouTube.details(video.id, language())).channel ?? undefined;
    } catch {
      // Said below.
    }
  }
  if (found) openChannel(found);
  else say(tr('Could not find the channel {0}', video.channel));
}

/** The items of [video]'s menu; [open] plays it as pressing its card does. */
export function VideoMenuItems(props: {
  video: VideoSummary;
  open?: () => void;
  actions?: CardActions;
}) {
  /** The card's own removal ("Not interested", "Remove from …"), with
   * Flutter's icon: a minus only where it just leaves a list. */
  const removal = () => {
    const onRemove = props.actions?.onRemove;
    if (!onRemove) return undefined;
    const plain = tr('Remove from this list');
    const label = props.actions?.removeLabel ?? plain;
    return {
      label,
      icon:
        label === plain ? ('minusCircle' as const) : ('thumbsDown' as const),
      run: () => onRemove(props.video),
    };
  };
  return (
    <>
      <If when={props.open}>
        {open => (
          <LineMenuItem icon="playFill" label={tr('Play')} onSelect={open()} />
        )}
      </If>
      <LineMenuItem
        icon="heart"
        fill={contains(FAVORITES, props.video.id)}
        label={
          contains(FAVORITES, props.video.id)
            ? tr('Remove from favorites')
            : tr('Favorites')
        }
        onSelect={() => favorite(props.video)}
      />
      <LineMenuItem
        icon="clock"
        fill={contains(WATCH_LATER, props.video.id)}
        label={
          contains(WATCH_LATER, props.video.id)
            ? tr('Remove from Watch later')
            : tr('Watch later')
        }
        onSelect={() => saveLater(props.video)}
      />
      <LineMenuItem
        icon="listPlus"
        label={tr('Add to playlist…')}
        onSelect={() => openAddToPlaylist(props.video)}
      />
      <LineMenuItem
        icon="playlist"
        label={tr('Play next')}
        onSelect={() => queueNext(props.video)}
      />
      <LineMenuItem
        icon="queue"
        label={tr('Add to play queue')}
        onSelect={() => queueLast(props.video)}
      />
      <If when={account().active}>
        <LineMenuItem
          icon="filmReel"
          label={tr('Save to YouTube playlist…')}
          onSelect={() => openSaveToYouTube(props.video)}
        />
      </If>
      <LineMenuItem
        icon="userCircle"
        label={tr('View channel')}
        onSelect={() => void viewChannel(props.video)}
      />
      <BlockItem video={props.video} />
      <If when={removal()}>
        {r => (
          <LineMenuItem icon={r().icon} label={r().label} onSelect={r().run} />
        )}
      </If>
      <MenuSeparator />
      <DownloadItems video={props.video} />
      <LineMenuItem
        icon="link"
        label={tr('Copy link')}
        onSelect={() => copy(watchUrl(props.video.id))}
      />
      <LineMenuItem
        icon="arrowSquareOut"
        label={tr('Open in browser')}
        onSelect={() => void openUrl(watchUrl(props.video.id))}
      />
    </>
  );
}
