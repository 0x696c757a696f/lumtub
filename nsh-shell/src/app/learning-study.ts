// What the learning pages share: the clock they count days by, the review
// of today and the languages the pack teaches.
import {signal, Storage} from 'nsh';
import {
  LevelTest,
  Learning,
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

/** Reads today's review again. */
export function refreshReview(): void {
  reviewToday.set(Reviews.today(clockOffset(), null));
}

/** The language the learning page speaks of first (`_defaultLevelLanguage`):
 * the first language the test is made for in which the learner has a
 * level, else the first with a dictionary, else the one the interface is
 * not in. */
export function studyLanguage(chinese: boolean): string {
  const s = learningState();
  const languages = LevelTest.languages();
  const level = (l: string) =>
    l === 'en'
      ? s.englishLevel >= 0
      : (s.levels.find(c => c.language === l)?.level ?? 0) >= 1;
  const ready = (l: string) =>
    s.packs.some(p => p.language === l && p.state !== 'missing');
  return (
    languages.find(level) ?? languages.find(ready) ?? (chinese ? 'en' : 'es')
  );
}

/** The learner's level in [language], none as -1 (English: an index of its
 * levels, others from 1). */
export function levelIn(language: string): number {
  const s = learningState();
  if (language === 'en') return s.englishLevel;
  const set = s.levels.find(c => c.language === language)?.level ?? 0;
  return set >= 1 ? set : -1;
}

/** The name of the learner's level in [language] as the language button
 * shows it ("B1+", "HSK 3"); empty for none. */
export function levelName(language: string): string {
  const level = levelIn(language);
  if (level < 0) return '';
  if (language === 'en') return ENGLISH_CEFR[level] ?? '';
  return Learning.levelNames(language)[level - 1] ?? '';
}

/** The CEFR step of each English level (`EnglishLevel.cefr`). */
const ENGLISH_CEFR = ['A2', 'B1', 'B1+', 'B2', 'B2+', 'C1', 'C2'];

/** How long until a card comes back, as the grade buttons say it
 * (`reviewIntervalLabel`). */
export function intervalLabel(ms: number): string {
  const minutes = Math.floor(ms / 60000);
  if (minutes < 60) return tr('{0} min', Math.max(1, minutes));
  const hours = Math.floor(ms / 3600000);
  if (hours < 24) return tr('{0} h', hours);
  const days = Math.round(ms / 86400000);
  if (days < 31) return tr('{0} d', days);
  if (days < 365) return tr('{0} mo', Math.round(days / 30));
  return tr('{0} y', (days / 365).toFixed(1));
}

/** The video whose study the Continue card asked to go on with: the watch
 * page of that video takes it up once its lines are read. */
export const resumeStudy = signal<string | null>(null);

/** Opens [video] at the moment a word was heard, at [atMs] (`watchVocabularyMoment`). */
export function watchMoment(video: string, title: string, atMs: number): void {
  playFrom(video, Math.max(0, atMs / 1000));
  navigate({
    name: 'watch',
    video: {
      id: video,
      kind: 'video',
      title,
      channel: '',
      channelId: '',
      live: false,
      members: false,
      length: '',
      count: '',
      thumbnail: `https://i.ytimg.com/vi/${video}/mqdefault.jpg`,
    },
  });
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
