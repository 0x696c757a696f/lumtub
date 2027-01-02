import {PictureWarmth} from '../ui/PictureWarmth';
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
import {tv} from '../app/tv';
import {clock} from '../app/clock';
import {isPhone, touchFirst} from '../app/form';
import {formatBytes} from '../app/local-data';
import {
  AlertDialog,
  Button,
  ButtonMenu,
  Icon,
  type IconName,
  LineMenuItem,
  Notice,
  ProgressBar,
  RippleButton,
  space,
  STATE_LAYER,
  type,
  HeadingLine,
  PageHeading,
  smoothWheel,
} from '../ui';

/** About how tall a download is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 96;

/** The button that opens a download's other actions on a phone. */
const MORE = {
  width: 48,
  height: 48,
  alignItems: 'center',
  justifyContent: 'center',
} as const;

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
      return [
        tr('Completed'),
        item.label ? tr(item.label) : qualityLabel(item.quality),
        item.size != null ? formatBytes(item.size) : '',
      ]
        .filter(p => p)
        .join(' · ');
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
  // A recording is left alone: a pause would end it.
  const moving = () =>
    list().items.filter(
      i => !i.live && (i.status === 'queued' || i.status === 'downloading'),
    ).length;
  const resting = () => list().items.filter(i => i.status === 'paused').length;
  const actAll = (pause: boolean) => {
    Downloads.pauseAll(pause);
    watchDownloads();
    list.set(Downloads.list());
  };
  const drop = async (item: DownloadItem) => {
    // One that nothing was saved for goes at once; one with part of a file
    // is asked about, as a mis-tap could lose hours of downloading.
    if (item.status !== 'done' && item.downloaded <= 0) {
      Downloads.remove(item.id, true);
      list.set(Downloads.list());
      return;
    }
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
      style={{
        paddingTop: tv() ? 0 : space.sm,
        gap: tv() ? space.sm : space.lg,
      }}
    >
      <HeadingLine gap={space.sm}>
        <PageHeading
          title={tr('Downloads')}
          subtitle={tr(
            '{0} videos · up to {1} at a time',
            list().items.length,
            list().concurrent,
          )}
        />
        <If when={moving() > 1}>
          <Button
            label={tr('Pause all')}
            icon="pauseFill"
            variant="secondary"
            onPress={() => actAll(true)}
          />
        </If>
        <If when={moving() === 0 && resting() > 1}>
          <Button
            label={tr('Resume all')}
            icon="playFill"
            variant="secondary"
            onPress={() => actAll(false)}
          />
        </If>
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
      </HeadingLine>
      <Text
        class="text-foreground select-text"
        style={{fontSize: type.caption, lineHeight: 16}}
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
            smoothWheel={smoothWheel()}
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
  const actions = () => {
    const {id, live, saving, status: state} = props.item;
    const act = (
      label: string,
      icon: IconName,
      run: () => void,
    ): {label: string; icon: IconName; run: () => void} => ({
      label,
      icon,
      run,
    });
    const list = [];
    if (active() && live && !saving)
      list.push(
        act(tr('Stop recording and save'), 'stop', () =>
          props.onAct(id, 'pause'),
        ),
      );
    if (active() && !live)
      list.push(
        act(tr('Pause'), 'pauseCircle', () => props.onAct(id, 'pause')),
      );
    if (state === 'paused' && !live)
      list.push(
        act(tr('Resume'), 'playCircle', () => props.onAct(id, 'resume')),
      );
    if ((active() || state === 'paused') && !saving)
      list.push(act(tr('Cancel'), 'x', () => props.onAct(id, 'cancel')));
    if (state === 'failed' || state === 'cancelled')
      list.push(
        act(tr('Retry'), 'arrowClockwise', () => props.onAct(id, 'resume')),
      );
    // Only a computer can show a file in its folder.
    if (state === 'done' && platform.os !== 'android' && platform.os !== 'ios')
      list.push(
        act(tr('Show in folder'), 'folderOpen', () =>
          Downloads.reveal(props.item.file ?? null),
        ),
      );
    if (!active())
      list.push(
        act(tr('Delete'), 'trashSimple', () => props.onDelete(props.item)),
      );
    return list;
  };
  /** How many stand as buttons; on a phone the rest go in a menu, so the
   * title keeps room to be read. */
  const shown = () =>
    isPhone() && actions().length > 2 ? 1 : actions().length;
  const facts = () => (
    <>
      <View
        class="bg-raised rounded-(--radius-thumbnail)"
        style={{
          width: isPhone() ? 96 : 160,
          height: isPhone() ? 54 : 90,
          overflow: 'hidden',
        }}
      >
        <Image
          src={props.item.thumbnail}
          accessible={false}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
        <PictureWarmth />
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
        {/* A paused one read from the disk does not know how far it was. */}
        <If
          when={
            props.item.status === 'downloading' ||
            (props.item.status === 'paused' && !!props.item.total)
          }
        >
          <ProgressBar
            value={fraction()}
            indeterminate={!props.item.total}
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
        {/* By label: a button stays, and keeps the focus, while the list
            is read again. */}
        <Each of={actions().slice(0, shown())} key={a => a.label}>
          {a => (
            <Button
              label={a().label}
              icon={a().icon}
              iconOnly
              variant="ghost"
              onPress={() => a().run()}
            />
          )}
        </Each>
        <If when={shown() < actions().length}>
          <ButtonMenu
            label={tr('More')}
            height={MORE.height}
            trigger={
              <View
                role="button"
                accessibilityLabel={tr('More')}
                class={`rounded-full ${STATE_LAYER}`}
                style={MORE}
              >
                <Icon name="dotsThreeVertical" size={20} />
              </View>
            }
          >
            <Each of={actions().slice(shown())} key={a => a.label}>
              {a => (
                <LineMenuItem
                  icon={a().icon}
                  label={a().label}
                  onSelect={() => a().run()}
                />
              )}
            </Each>
          </ButtonMenu>
        </If>
      </View>
    </View>
  );
}
