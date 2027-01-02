// DeArrow's titles and thumbnails in place of YouTube's (lib/dearrow.dart):
// looked up a few at a time as cards show, by the hash prefix of the id, and
// kept for the session. Off unless Settings turns either part on.
import {thumbnailFile} from './looks';
import {signal} from 'nsh';
import {Extras, type VideoBranding} from 'lumtub-native';
import {deArrowThumbnails, deArrowTitles} from './preferences';

/** Lookups running at once, so a page of cards does not open twenty. */
const RUNNING_MOST = 4;
/** The most answers kept before they are all forgotten. */
const KEPT_MOST = 5000;
/** One redraw for a burst of answers, in milliseconds. */
const SETTLE = 150;

/** Video id to its branding; videos still asked for have none. */
const brandings = signal(new Map<string, VideoBranding>());
const asked = new Set<string>();
const waiting: string[] = [];
let running = 0;
let answers = new Map<string, VideoBranding>();
let settling: ReturnType<typeof setTimeout> | undefined;

function pump(): void {
  while (running < RUNNING_MOST && waiting.length > 0) {
    // The newest cards first: those on screen now.
    const id = waiting.pop() as string;
    running++;
    void Extras.branding(id, deArrowTitles(), deArrowThumbnails())
      .catch(() => ({title: '', thumbnail: ''}))
      .then(found => {
        running--;
        answers.set(id, found);
        settling ??= setTimeout(publish, SETTLE);
        pump();
      });
  }
}

function publish(): void {
  settling = undefined;
  const next =
    brandings().size + answers.size > KEPT_MOST
      ? new Map<string, VideoBranding>()
      : new Map(brandings());
  for (const [id, found] of answers) next.set(id, found);
  answers = new Map();
  brandings.set(next);
}

/** [id]'s branding once looked up; asks for it the first time. */
function brandingOf(id: string): VideoBranding | undefined {
  const known = brandings().get(id);
  if (known || asked.has(id)) return known;
  asked.add(id);
  waiting.push(id);
  pump();
  return undefined;
}

/** The title to show for video [id], called [title] on YouTube; a
 * playlist's own, as DeArrow knows only videos. */
export function titleFor(video: {
  id: string;
  title: string;
  kind?: string;
}): string {
  if (!deArrowTitles() || !video.id || video.kind === 'playlist')
    return video.title;
  return brandingOf(video.id)?.title || video.title;
}

/** YouTube's own picture of [video], at the size Settings chose; [small],
 * for a row's little picture, at the least one, which costs the least memory
 * and data. */
export function ownThumbnail(
  video: {thumbnail: string},
  small?: boolean,
): string {
  return video.thumbnail.replace(
    /\/(mq|hq|sd|maxres)default\.jpg$/,
    `/${small ? 'mqdefault' : thumbnailFile()}.jpg`,
  );
}

/** The thumbnail to show for video [id]. */
export function thumbnailFor(
  video: {id: string; thumbnail: string; kind?: string},
  small?: boolean,
): string {
  const own = ownThumbnail(video, small);
  if (!deArrowThumbnails() || !video.id || video.kind === 'playlist')
    return own;
  return brandingOf(video.id)?.thumbnail || own;
}

/** Forgets what was looked up, as the parts asked for changed. */
export function forgetBrandings(): void {
  asked.clear();
  waiting.length = 0;
  answers = new Map();
  brandings.set(new Map());
}
