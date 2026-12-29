// AI 概览 of the video playing (lib/app/video_details.dart): the summary
// asked of the AI interface, and its chapters on the progress bar of a
// video that has none of its own.

import {signal} from 'nsh';
import {
  type Chapter,
  type Overview,
  type Playable,
  Summary,
  type VideoSummary,
  type WatchDetails,
} from 'lumtub-native';
import {clock} from './clock';
import {language, tr} from './l10n';

/** The most videos whose AI chapters are kept. */
const KEPT = 30;

/** The chapters of the overviews shown this run, by video id, oldest first. */
const chaptersByVideo = signal<[string, Chapter[]][]>([]);

/** The chapters on the progress bar of video [id]: its [own], else those
 * of its AI 概览 once shown. */
export function barChapters(id: string, own: Chapter[]): Chapter[] {
  return own.length > 0
    ? own
    : (chaptersByVideo().find(([kept]) => kept === id)?.[1] ?? []);
}

/** Whether the chapters of video [id] on the progress bar are AI 概览's, as
 * it has none of [own]. */
export function chaptersByAi(id: string, own: Chapter[]): boolean {
  return own.length === 0 && barChapters(id, own).length > 0;
}

/** Puts the chapters of [overview] on the progress bar of video [id] when it
 * has none of its own and they are at least two. */
function useChapters(
  id: string,
  own: Chapter[],
  overview: Overview | null,
): void {
  if (own.length > 0 || !overview || overview.chapters.length < 2) return;
  const chapters = overview.chapters.map(c => ({
    start: c.start,
    title: c.title,
  }));
  const entry: [string, Chapter[]] = [id, chapters];
  chaptersByVideo.set(
    [...chaptersByVideo().filter(([kept]) => kept !== id), entry].slice(-KEPT),
  );
}

/** AI 总结 of [video] from its subtitles in the language spoken, or from its
 * description and chapters when it has none; rejects with a message to show
 * through `trMessage`. */
export async function summarize(
  video: VideoSummary,
  playable: Playable,
  details: WatchDetails | undefined,
): Promise<string> {
  const own = details?.chapters ?? [];
  const body = await Summary.summarize(
    video.id,
    playable.source,
    language(),
    details?.title || video.title,
    details?.description ?? '',
    playable.subtitles,
    own,
    tr(
      'This video has no subtitles. This summary uses only the title, description and chapters, so it may be incomplete.',
    ),
    playable.language,
  );
  useChapters(video.id, own, Summary.overview(body));
  return body;
}

/** [overview] as plain text with times, for copying. */
export function overviewText(overview: Overview): string {
  const chapters = overview.chapters.map(
    c =>
      `[${clock(c.start)}] ${c.title}${c.summary ? `\n    ${c.summary}` : ''}`,
  );
  const quotes = overview.quotes.map(
    q =>
      `[${clock(q.at)}] “${q.text}”${q.translation ? `\n    ${q.translation}` : ''}`,
  );
  return [
    overview.about,
    chapters.length > 0 ? [tr('Chapters'), ...chapters].join('\n') : '',
    quotes.length > 0 ? [tr('Key quotes'), ...quotes].join('\n') : '',
  ]
    .filter(part => part)
    .join('\n\n');
}
