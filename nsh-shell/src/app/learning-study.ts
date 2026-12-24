// What the learning pages share: the clock they count days by, the review
// of today and the languages the pack teaches.
import {signal, Storage} from 'nsh';
import {
  LearningHome,
  LevelVideos,
  Reviews,
  type ReviewToday,
} from 'lumtub-native';
import {learningState} from './learning';
import {tr} from './l10n';
import {navigate} from './nav';
import {playFrom} from './progress';

/** The minutes the local clock is east of UTC, which the Rust side counts
 * days by. */
export const clockOffset = (): number => -new Date().getTimezoneOffset();

/** Today's review, read again after each grade. */
export const reviewToday = signal<ReviewToday>(
  Reviews.today(clockOffset(), null),
);

/** Today's review as it stands; only of the words heard in [video] when
 * given. */
export function reviewOf(video: string | null = null): ReviewToday {
  learningState();
  return Reviews.today(clockOffset(), video);
}

/** Reads today's review again. */
export function refreshReview(): void {
  reviewToday.set(reviewOf());
}

/** The language the learning page speaks of first. */
export function studyLanguage(chinese: boolean): string {
  learningState();
  return LearningHome.studyLanguage(chinese);
}

/** The learner's level in [language], none as -1 (English: an index of its
 * levels, others from 1). */
export function levelIn(language: string): number {
  learningState();
  return LearningHome.levelIn(language);
}

/** The name of the learner's level in [language] as the language button
 * shows it ("B1+", "HSK 3"); empty for none. */
export function levelName(language: string): string {
  learningState();
  return LearningHome.levelName(language);
}

/** How long until a card comes back, as the grade buttons say it
 * (`reviewIntervalLabel`). */
export function intervalLabel(ms: number): string {
  const {unit, amount} = LearningHome.interval(ms);
  switch (unit) {
    case 'min':
      return tr('{0} min', amount);
    case 'h':
      return tr('{0} h', amount);
    case 'd':
      return tr('{0} d', amount);
    case 'mo':
      return tr('{0} mo', amount);
    default:
      return tr('{0} y', amount);
  }
}

/** The video whose study the Continue card asked to go on with: the watch
 * page of that video takes it up once its lines are read. */
export const resumeStudy = signal<string | null>(null);

/** Opens [video] at the moment a word was heard, at [atMs] (`watchVocabularyMoment`). */
export function watchMoment(video: string, title: string, atMs: number): void {
  playFrom(video, Math.max(0, atMs / 1000));
  navigate({name: 'watch', video: LearningHome.heardIn(video, title)});
}

/** Counts the times a video's difficulty was read, so the badges on the
 * video cards are drawn again. */
export const difficultyRevision = signal(0);

/** What the learning page keeps between visits: the language it speaks of
 * and the languages whose level it has asked for (`markLevelAsked`). */
interface Kept {
  language?: string;
  asked: string[];
}
const KEPT = 'learning.picks';
export const kept = signal<Kept>({asked: []});
void Storage.getItem(KEPT)
  .then(raw => raw && kept.set({asked: [], ...JSON.parse(raw)}))
  .catch(() => undefined);

/** Keeps [change] of what the learning page remembers, in the file the
 * Flutter app keeps it in too (`level-videos.json`). */
export function keep(change: Partial<Kept>): void {
  kept.set({...kept(), ...change});
  if (change.language) LevelVideos.choose(change.language, null);
  for (const language of change.asked ?? [])
    LevelVideos.markLevelAsked(language);
  void Storage.setItem(KEPT, JSON.stringify(kept()));
}
