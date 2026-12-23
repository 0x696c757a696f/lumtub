import {
  effect,
  Image,
  lifecycle,
  List,
  platform,
  signal,
  Text,
  View,
} from 'nsh';
import {scrollKeys} from '../app/page-scroll';
import {
  Downloads,
  type DownloadItem,
  type DownloadList,
  type VideoSummary,
} from 'lumtub-native';
import {Failures} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {downloadsRunning, watchDownloads} from '../app/download-toast';
import {page} from '../app/nav';
import {videoOf} from '../app/queue';
import {say} from '../app/say';
import {clock} from '../app/clock';
import {isPhone, touchFirst} from '../app/form';
import {formatBytes} from '../app/local-data';
import {
  AlertDialog,
  Button,
  Notice,
  ProgressBar,
  RippleButton,
  space,
  STATE_LAYER,
  type,
  PageHeading,
} from '../ui';

/** About how tall a download is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 96;

/** How often the list is read while the page is open, in milliseconds. */
const REFRESH = 1000;
/** The qualities offered, as the Flutter app's `DownloadQuality`. */
export const QUALITIES = [
  {value: 'best', label: 'Best quality'},
  {value: 'p1080', label: '1080p'},
  {value: 'p720', label: '720p'},
  {value: 'audio', label: 'Audio only (m4a)'},
] as const;

function qualityLabel(value: string): string {
  return tr(QUALITIES.find(q => q.value === value)?.label ?? 'Best quality');
}

/** The status line of a download (lib/ui/pages/downloads_page.dart `_status`). */
function status(item: DownloadItem): string {
  switch (item.status) {
    case 'queued':
      return tr('Waiting');
    case 'downloading': {
      if (item.live) {
        if (item.saving) return tr('Saving the recording…');
        return [
          tr('Recording'),
          formatBytes(item.downloaded),
          item.speed != null ? `${formatBytes(Math.round(item.speed))}/s` : '',
        ]
          .filter(p => p)
          .join(' · ');
      }
      const fraction = item.total
        ? Math.min(1, item.downloaded / item.total)
        : null;
      const parts = [
        fraction != null ? `${(fraction * 100).toFixed(1)}%` : '',
        item.total
          ? `${formatBytes(item.downloaded)} / ${formatBytes(item.total)}`
          : '',
        item.speed != null ? `${formatBytes(Math.round(item.speed))}/s` : '',
        item.eta != null ? tr('{0} left', clock(item.eta)) : '',
      ].filter(p => p);
      return parts.length ? parts.join(' · ') : tr('Downloading…');
    }
    case 'paused':
      return tr('Paused');
    case 'done':
      return `${tr('Completed')} · ${qualityLabel(item.quality)}`;
    case 'failed':
      return tr(
        'Download failed: {0}',
        trMessage(Failures.download(item.error ?? '')),
      );
    default:
      return tr('Canceled');
  }
}

/** Records live [video] from now until it ends or is stopped on the
 * Downloads page. */
export function recordLive(video: VideoSummary): boolean {
  const localMs = Date.now() - new Date().getTimezoneOffset() * 60_000;
  const added = Downloads.record(video.id, video.title, video.channel, localMs);
  watchDownloads();
  say(
    added
      ? tr('Recording the live stream; stop it in Downloads')
      : tr('Already in the download list'),
  );
  return added;
}

/** Adds [video] at [quality]; the Downloads page shows how it goes. */
export function download(video: VideoSummary, quality: string): boolean {
  const added = Downloads.add(video.id, video.title, video.channel, quality);
  watchDownloads();
  say(added ? tr('Added to downloads') : tr('Already in the download list'));
  return added;
}

/** Downloads (lib/ui/pages/downloads_page.dart): the list shared with the
 * Flutter app, each with its progress and actions, and the folder. */
export function DownloadsPage(props: {onOpen: (video: VideoSummary) => void}) {
  const list = signal<DownloadList>(Downloads.list());
  // Read again when the page shows, and each second while a download runs;
  // not at rest under another page nor behind another window.
  effect(() => {
    if (page().name !== 'downloads' || lifecycle() === 'background') return;
    list.set(Downloads.list());
    if (!downloadsRunning()) return;
    const timer = setInterval(() => list.set(Downloads.list()), REFRESH);
    return () => clearInterval(timer);
  });
  const act = (id: string, action: string) => {
    Downloads.act(id, action);
    watchDownloads();
    list.set(Downloads.list());
  };
  const drop = async (item: DownloadItem) => {
    const answer = await AlertDialog.show({
      title: tr('Delete this download?'),
      description: tr(
        'Remove it from the list only, or also delete the video file on disk.',
      ),
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'list', label: tr('Remove from list only')},
        {id: 'files', label: tr('Delete the files too'), role: 'destructive'},
      ],
      closeOnEscape: true,
    });
    if (answer.action === 'list' || answer.action === 'files') {
      Downloads.remove(item.id, answer.action === 'files');
      list.set(Downloads.list());
    }
  };
  const header = () => (
    <View
      style={{paddingTop: space.lg, paddingBottom: space.lg, gap: space.xs}}
    >
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          // Bottoms lined up beside the heading (`HeadingLine`).
          alignItems: isPhone() ? 'center' : 'flex-end',
          gap: space.md,
        }}
      >
        <PageHeading
          title={tr('Downloads')}
          subtitle={tr(
            '{0} videos · up to {1} at a time',
            list().items.length,
            list().concurrent,
          )}
        />
        <If when={!touchFirst}>
          <Button
            label={tr('Change location')}
            icon="folderOpen"
            variant="secondary"
            onPress={async () => {
              const folder = await Downloads.changeDirectory();
              if (folder) list.set(Downloads.list());
            }}
          />
        </If>
        <If when={platform.os !== 'android' && platform.os !== 'ios'}>
          <Button
            label={tr('Open folder')}
            icon="arrowSquareOut"
            variant="primary"
            onPress={() => Downloads.reveal(null)}
          />
        </If>
      </View>
      <Text
        class="text-muted-foreground select-text"
        style={{fontSize: type.caption}}
      >
        {tr('Saved in: {0}', list().directory)}
      </Text>
    </View>
  );
  return (
    <View style={{flex: 1}}>
      <If
        when={list().items.length === 0}
        else={
          <List
            each={list().items}
            keyExtractor={item => item.id}
            estimatedItemSize={ROW_ESTIMATE}
            header={header()}
            style={{flex: 1}}
            contentClass="px-6 pb-6"
            {...scrollKeys()}
          >
            {item => (
              <DownloadRow
                item={item()}
                onPlay={i => props.onOpen(videoOf(i.id, i.title, i.channel))}
                onAct={act}
                onDelete={i => void drop(i)}
              />
            )}
          </List>
        }
      >
        <View style={{paddingHorizontal: space.xl}}>{header()}</View>
        <Notice
          icon="arrowCircleDown"
          title={tr('No downloads yet')}
          detail={tr(
            'Choose "Download" in a video\'s menu or on its watch page. The video is saved on this computer and plays offline afterwards.',
          )}
        />
      </If>
    </View>
  );
}

/** One download; a finished one plays when pressed. */
function DownloadRow(props: {
  item: DownloadItem;
  onPlay: (item: DownloadItem) => void;
  onAct: (id: string, action: string) => void;
  onDelete: (item: DownloadItem) => void;
}) {
  const fraction = () =>
    props.item.total
      ? Math.min(100, (props.item.downloaded / props.item.total) * 100)
      : 0;
  const active = () =>
    props.item.status === 'queued' || props.item.status === 'downloading';
  const facts = () => (
    <>
      <View
        class="bg-muted rounded-(--radius-thumbnail)"
        style={{width: 160, height: 90, overflow: 'hidden'}}
      >
        <Image
          src={props.item.thumbnail}
          accessible={false}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
      </View>
      <View style={{flex: 1, gap: space.xs}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600', numberOfLines: 2}}
        >
          {props.item.title || props.item.id}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, numberOfLines: 1}}
        >
          {props.item.channel}
        </Text>
        <Text
          class={
            props.item.status === 'failed'
              ? 'text-destructive'
              : 'text-muted-foreground'
          }
          style={{fontSize: type.caption, numberOfLines: 2}}
        >
          {status(props.item)}
        </Text>
        <If when={active()}>
          <ProgressBar
            value={fraction()}
            indeterminate={props.item.status === 'queued' || !props.item.total}
            label={props.item.title}
          />
        </If>
      </View>
    </>
  );
  return (
    <View
      class="border-b border-border"
      style={{
        flexDirection: 'row',
        gap: space.md,
        paddingVertical: space.md,
        alignItems: 'center',
      }}
    >
      <If
        when={props.item.status === 'done'}
        else={
          <View style={{flex: 1, flexDirection: 'row', gap: space.md}}>
            {facts()}
          </View>
        }
      >
        <RippleButton
          accessibilityLabel={`${props.item.title || props.item.id}, ${status(props.item)}`}
          onPress={() => props.onPlay(props.item)}
          class={`rounded-(--radius-lg) ${STATE_LAYER} focus-visible:ring-2 focus-visible:ring-ring`}
          style={{flex: 1, flexDirection: 'row', gap: space.md}}
        >
          {facts()}
        </RippleButton>
      </If>
      <View style={{flexDirection: 'row', gap: space.xs}}>
        <If when={active() && props.item.live && !props.item.saving}>
          <Button
            label={tr('Stop recording and save')}
            icon="stop"
            iconOnly
            variant="ghost"
            onPress={() => props.onAct(props.item.id, 'pause')}
          />
        </If>
        <If when={active() && !props.item.live}>
          <Button
            label={tr('Pause')}
            icon="pauseCircle"
            iconOnly
            variant="ghost"
            onPress={() => props.onAct(props.item.id, 'pause')}
          />
        </If>
        <If when={props.item.status === 'paused' && !props.item.live}>
          <Button
            label={tr('Resume')}
            icon="playCircle"
            iconOnly
            variant="ghost"
            onPress={() => props.onAct(props.item.id, 'resume')}
          />
        </If>
        <If
          when={
            (active() || props.item.status === 'paused') && !props.item.saving
          }
        >
          <Button
            label={tr('Cancel')}
            icon="x"
            iconOnly
            variant="ghost"
            onPress={() => props.onAct(props.item.id, 'cancel')}
          />
        </If>
        <If
          when={
            props.item.status === 'failed' || props.item.status === 'cancelled'
          }
        >
          <Button
            label={tr('Retry')}
            icon="arrowClockwise"
            iconOnly
            variant="ghost"
            onPress={() => props.onAct(props.item.id, 'resume')}
          />
        </If>
        <If when={props.item.status === 'done'}>
          <Button
            label={tr('Show in folder')}
            icon="folderOpen"
            iconOnly
            variant="ghost"
            onPress={() => Downloads.reveal(props.item.file ?? null)}
          />
        </If>
        <If when={!active()}>
          <Button
            label={tr('Delete')}
            icon="trashSimple"
            iconOnly
            variant="ghost"
            onPress={() => props.onDelete(props.item)}
          />
        </If>
      </View>
    </View>
  );
}
