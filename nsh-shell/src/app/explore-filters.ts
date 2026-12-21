// The Explore page's Region and Language filters, kept across runs as the
// Flutter app keeps them (lib/explore_filters.dart `ExploreRegion` and
// `ExploreLanguage`, `exploreRegion` and `exploreLanguage`).
import {signal, Storage} from 'nsh';
import {Explore} from 'lumtub-native';

/** Where explore's videos are popular, "All regions" first; each region's
 * name is in English and `gl` is YouTube's for it. */
export const REGIONS = Explore.regions();

/** The languages explore's videos are in, in the core's order (a language's
 * place here is what the core is asked), "All languages" first. */
export const LANGUAGES = Explore.languages();

/** The region picked, by its `gl`; empty for any. */
export const exploreRegion = signal('');
/** The language picked, by its place in [LANGUAGES]; 0 for any. */
export const exploreLanguage = signal(0);

const KEY = 'exploreFilters';

/** The last write: each waits for the one before, so two quick picks
 * can't land out of order and leave the older choice kept. */
let saved: Promise<unknown> = Promise.resolve();

function save(): void {
  saved = saved
    .catch(() => undefined)
    .then(() =>
      Storage.setItem(
        KEY,
        JSON.stringify({region: exploreRegion(), language: exploreLanguage()}),
      ),
    );
}

/** Picks the region ([gl], empty for any) and keeps it. */
export function pickRegion(gl: string): void {
  exploreRegion.set(gl);
  save();
}

/** Picks the language (its place in [LANGUAGES]) and keeps it. */
export function pickLanguage(index: number): void {
  exploreLanguage.set(index);
  save();
}

/** Reads the kept choices. */
export async function startExploreFilters(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept = (raw ? JSON.parse(raw) : {}) as {
      region?: unknown;
      language?: unknown;
    };
    if (REGIONS.some(r => r.gl === kept.region))
      exploreRegion.set(kept.region as string);
    if (
      typeof kept.language === 'number' &&
      Number.isInteger(kept.language) &&
      kept.language >= 0 &&
      kept.language < LANGUAGES.length
    )
      exploreLanguage.set(kept.language);
  } catch {
    // A damaged file leaves the filters off.
  }
}

/** A Type or Viewpoint choice: words added to the zone's search, so it
 * leans the results rather than sorting them (`WordFilter`). The first
 * choice is "any". */
export interface WordChoice {
  label: string;
  words: string;
}

/** Type for every zone but Religion & faith (`ContentFormat`). */
const FORMATS: WordChoice[] = [
  {label: 'Any', words: ''},
  {label: 'Tutorials', words: 'tutorial 教程'},
  {label: 'Lectures and courses', words: 'lecture course 课程'},
  {label: 'Documentary', words: 'documentary 纪录片'},
  {label: 'Interviews and podcasts', words: 'interview podcast 访谈'},
  {label: 'Reviews', words: 'review 评测'},
  {label: 'Explainers', words: 'explained analysis 解析'},
  {label: 'News', words: 'news 新闻'},
  {label: 'Vlog', words: 'vlog'},
  {label: 'Compilations', words: 'compilation 合集'},
];

/** Viewpoint for every zone but Religion & faith (`ContentView`). */
const VIEWS: WordChoice[] = [
  {label: 'Any', words: ''},
  {label: 'Beginner-friendly', words: 'beginner explained 入门'},
  {label: 'In depth', words: 'in-depth expert 深度'},
  {label: 'Critical', words: 'critique criticism 批评'},
  {label: 'Comparisons and debates', words: 'debate versus 对比'},
  {label: 'First-hand', words: 'my experience 亲身经历'},
];

/** Type for Religion & faith (`FaithFormat`). */
const FAITH_FORMATS: WordChoice[] = [
  {label: 'Any', words: ''},
  {label: 'Lecture', words: 'lecture 讲座'},
  {label: 'Documentary', words: 'documentary 纪录片'},
  {label: 'Liturgy', words: 'liturgy 礼仪'},
  {label: 'Interview', words: 'interview 访谈'},
  {label: 'Debate', words: 'debate 辩论'},
  {label: 'Music', words: 'music 音乐'},
  {label: 'News', words: 'news 新闻'},
];

/** Viewpoint for Religion & faith (`FaithView`). */
const FAITH_VIEWS: WordChoice[] = [
  {label: 'Any', words: ''},
  {label: 'From within a faith', words: 'sermon testimony 信仰分享'},
  {label: 'Neutral scholarship', words: 'academic lecture university'},
  {label: 'Critical discussion', words: 'critique criticism'},
  {label: 'Interfaith dialogue', words: 'interfaith dialogue'},
];

/** The types a zone offers: its own list in Religion & faith. */
export function formatsOf(faith: boolean): WordChoice[] {
  return faith ? FAITH_FORMATS : FORMATS;
}

/** The viewpoints a zone offers: its own list in Religion & faith. */
export function viewsOf(faith: boolean): WordChoice[] {
  return faith ? FAITH_VIEWS : VIEWS;
}

/** How sharp the videos are, by the names the Rust side reads
 * (`SearchQuality`). */
export const QUALITIES = [
  {value: 'any', label: 'Any quality'},
  {value: 'hd', label: 'HD 1080p'},
  {value: 'uhd', label: '4K'},
  {value: 'hdr', label: 'HDR'},
];

/** The Type, Viewpoint and Quality picked and whether only videos from
 * before generative AI are asked for; each resets with the app. */
export const exploreFormat = signal('Any');
export const exploreView = signal('Any');
export const exploreQuality = signal('any');
export const exploreBeforeAi = signal(false);

/** The words of the choice named [label] among [choices], none when it is
 * not offered there (a zone of another kind kept the choice). */
export function wordsOf(choices: WordChoice[], label: string): string {
  return choices.find(c => c.label === label)?.words ?? '';
}
