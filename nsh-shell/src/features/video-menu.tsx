// A video's context menu (lib/ui/video_card.dart `showVideoMenu`).
import {openUrl, Text} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {account} from '../app/account';
import {tr} from '../app/l10n';
import {contains, FAVORITES, saveLater, WATCH_LATER} from '../app/playlists';
import {queueLast, queueNext} from '../app/queue';
import {Icon, MenuItem, MenuSeparator, type} from '../ui';
import type {CardActions} from '../ui/VideoMenu';
import {openChannel} from './channel';
import {DownloadItems} from './download-dialog';
import {BlockItem} from './filters';
import {favorite, openAddToPlaylist} from './playlists';
import {copy, watchUrl} from './watch-details';
import {openSaveToYouTube} from './youtube-actions';

/** One row of the menu: an icon and its words. */
function Row(props: {
  icon:
    | 'playFill'
    | 'heart'
    | 'clock'
    | 'listPlus'
    | 'playlist'
    | 'queue'
    | 'filmReel'
    | 'userCircle'
    | 'link'
    | 'minusCircle'
    | 'thumbsDown';
  label: string;
  fill?: boolean;
  onSelect: () => void;
}) {
  return (
    <MenuItem onSelect={props.onSelect}>
      <Icon name={props.icon} size={16} fill={props.fill} />
      <Text style={{fontSize: type.body}}>{props.label}</Text>
    </MenuItem>
  );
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
        {open => <Row icon="playFill" label={tr('Play')} onSelect={open()} />}
      </If>
      <Row
        icon="heart"
        fill={contains(FAVORITES, props.video.id)}
        label={
          contains(FAVORITES, props.video.id)
            ? tr('Remove from favorites')
            : tr('Favorites')
        }
        onSelect={() => favorite(props.video)}
      />
      <Row
        icon="clock"
        fill={contains(WATCH_LATER, props.video.id)}
        label={
          contains(WATCH_LATER, props.video.id)
            ? tr('Remove from Watch later')
            : tr('Watch later')
        }
        onSelect={() => saveLater(props.video)}
      />
      <Row
        icon="listPlus"
        label={tr('Add to playlist…')}
        onSelect={() => openAddToPlaylist(props.video)}
      />
      <Row
        icon="playlist"
        label={tr('Play next')}
        onSelect={() => queueNext(props.video)}
      />
      <Row
        icon="queue"
        label={tr('Add to play queue')}
        onSelect={() => queueLast(props.video)}
      />
      <If when={account().active}>
        <Row
          icon="filmReel"
          label={tr('Save to YouTube playlist…')}
          onSelect={() => openSaveToYouTube(props.video)}
        />
      </If>
      <If when={props.video.channelId}>
        <Row
          icon="userCircle"
          label={tr('View channel')}
          onSelect={() =>
            openChannel({
              id: props.video.channelId,
              name: props.video.channel,
              avatar: '',
              subscribers: '',
            })
          }
        />
      </If>
      <BlockItem video={props.video} />
      <If when={removal()}>
        {r => <Row icon={r().icon} label={r().label} onSelect={r().run} />}
      </If>
      <MenuSeparator />
      <DownloadItems video={props.video} />
      <Row
        icon="link"
        label={tr('Copy link')}
        onSelect={() => copy(watchUrl(props.video.id))}
      />
      <MenuItem onSelect={() => void openUrl(watchUrl(props.video.id))}>
        <Icon name="arrowSquareOut" size={16} />
        <Text style={{fontSize: type.body}}>{tr('Open in browser')}</Text>
      </MenuItem>
    </>
  );
}
