// What the watch page lends to what reads one of its subtitle lines: the
// word card, the subtitle list and the explanation of a line.
import {signal} from 'nsh';
import type {SubtitleLine} from 'lumtub-native';

/** The video playing and its subtitle lines. */
export interface LinePlayer {
  id: () => string;
  title: () => string;
  /** The first subtitle is one a machine heard (`mainSubtitleAutomatic`). */
  automatic: () => boolean;
  position: () => number;
  volume: () => number;
  /** The language tags of the subtitles shown. */
  heard: () => string[];
  playing: () => boolean;
  pause: (on: boolean) => void;
  lines: () => SubtitleLine[];
  /** The study hides the subtitles now (`studyHidesSubtitles`). */
  hidden: () => boolean;
  /** Plays the line said at a second once and pauses as it ends
   * (`playLineOnce`). */
  hear: (at: number) => void;
  /** The learner's own recording of the line that starts at a second is
   * kept, and can be played after the original. */
  taken: (start: number) => boolean;
  compare: (start: number) => void;
}

/** The player of the video being watched; none away from one. */
export const linePlayer = signal<LinePlayer | undefined>(undefined);

/** How far beside a line a moment still belongs to it, in seconds. */
const SLACK = 0.3;
/** How many lines on either side a line is explained with. */
const EXPLAINED_WITH = 3;

/** The place among [lines] (in order of start) of the last one said around
 * [at] seconds, -1 for none (`_lineAround`). */
export function lineAround(lines: SubtitleLine[], at: number): number {
  return lines.findLastIndex(l => l.start - SLACK <= at && at <= l.end + SLACK);
}

const flat = (text: string) => text.replace(/\n/g, ' ').trim();

/** The lines before and after the one that reads [sentence] nearest [at]
 * seconds (`neighbouringLines`). */
export function neighbours(
  lines: SubtitleLine[],
  sentence: string,
  at: number,
): string[] {
  const wanted = flat(sentence);
  let best = -1;
  lines.forEach((line, i) => {
    if (flat(line.text) !== wanted) return;
    const nearer =
      best < 0 || Math.abs(line.start - at) < Math.abs(lines[best]!.start - at);
    if (nearer) best = i;
  });
  return best < 0
    ? []
    : [lines[best - 1], lines[best + 1]].flatMap(l =>
        l ? [flat(l.text)] : [],
      );
}

/** The lines on either side of line [i], for reading it in place. */
export const beside = (lines: SubtitleLine[], i: number): string[] =>
  [
    ...lines.slice(Math.max(0, i - EXPLAINED_WITH), i),
    ...lines.slice(i + 1, i + 1 + EXPLAINED_WITH),
  ].map(line => line.text);
