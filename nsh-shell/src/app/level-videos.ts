// 按水平找视频 (lib/learning/level_videos.dart, lib/ui/learning/level_videos_page.dart):
// what the learning page and its "See more" page share. The finding,
// measuring and ordering of videos is done in Rust (`LevelVideos`); this
// puts it into words.
import {signal} from 'nsh';
import {
  LevelVideos,
  type LevelFound,
  type LevelVideo,
  type LevelView,
} from 'lumtub-native';
import {language as interfaceLanguage, tr} from './l10n';
import {difficultyRevision} from './learning-study';
import {learningMode} from './preferences';
import {learningState} from './learning';

/** The kinds of video, in the order the pages offer them. */
export const KINDS = ['graded', 'native', 'lessons'] as const;
export type Kind = (typeof KINDS)[number];

/** The languages lessons can be explained in. */
export const EXPLAINED = LevelVideos.explainedLanguages();

/** What the page kept: the lessons' language and the free allowance. */
export const picks = signal<LevelView>(LevelVideos.view());

/** Reads what the page kept again, after something changed it. */
export function refreshPicks(): void {
  picks.set(LevelVideos.view());
}

/** The language lessons are explained in until the learner picks one:
 * the interface language (`interfaceExploreLanguage`). */
export function explainedIn(): string {
  return LevelVideos.explainedIn(
    picks().explainedIn ?? null,
    interfaceLanguage(),
  );
}

/** Why videos of [language] cannot be measured now: `learningOff` or
 * `dictionary`; empty when they can. Read again as the pack changes. */
export function blockOf(language: string): string {
  learningState();
  return LevelVideos.block(language, learningMode());
}

/** The videos for a learner of [language] (`spokenVideoList`,
 * `lessonVideoList`): [rounds] times the budget of new videos read at most,
 * [limit] videos at most. With [stream] the videos come in parts: false
 * starts, true goes on. */
export async function findVideos(
  language: string,
  kind: Kind,
  band: number,
  rounds: number,
  limit: number,
  stream?: boolean,
): Promise<LevelFound> {
  const found = await LevelVideos.find(
    language,
    kind,
    band,
    rounds,
    limit,
    explainedIn(),
    learningMode(),
    interfaceLanguage(),
    stream ?? null,
  );
  refreshPicks();
  difficultyRevision.set(difficultyRevision() + 1);
  return found;
}

/** A band's name. */
export const bandName = (band: number) =>
  tr(['Easy', 'Just right', 'Challenging', 'Difficult', 'Too hard'][band]);

/** What a band means for the words known. */
export function bandHint(band: number): string {
  return [
    tr(
      'You know 98% or more of what is said: for relaxed listening and fluency.',
    ),
    tr(
      'You know about 95 to 98% of what is said: easy to follow, with new words to learn.',
    ),
    tr(
      'You know about 90 to 95%: for careful listening, looking words up and playing lines again.',
    ),
    tr(
      'You know about 80 to 90%: you will need the subtitles and many lookups.',
    ),
    tr(
      'You know less than 80%: most lines would stop for a word. The other tabs leave these out.',
    ),
  ][band];
}

/** "≈96% known · 4 new words a minute", with the pace when it is not
 * everyday and a note when YouTube's automatic captions were read. */
export function readingLine(video: LevelVideo): string {
  return [
    tr('≈{0}% known', Math.floor((video.known ?? 0) * 100)),
    tr('{0} new words a minute', Math.round(video.newPerMinute)),
    video.pace === 0 ? tr('Slow speech') : '',
    video.pace === 2 ? tr('Fast speech') : '',
    video.doubtful
      ? tr('Subtitles may be unreliable')
      : video.automatic
        ? tr('From automatic captions')
        : '',
  ]
    .filter(part => part)
    .join(' · ');
}

/** Why each of [found]'s videos is there, by id: what was read of it, or
 * for a lesson that it names the learner's level. */
export function reasons(found: LevelFound | undefined): Map<string, string> {
  const out = new Map<string, string>();
  for (const v of found?.videos ?? []) {
    if (v.known != null) out.set(v.video.id, readingLine(v));
    else if (v.forLevel && found?.tag)
      out.set(v.video.id, tr('For your level ({0})', found.tag));
  }
  return out;
}
