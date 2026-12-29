// The Explore page's Region and Language filters, kept across runs as the
// Flutter app keeps them (`exploreRegion` and `exploreLanguage`), and the
// other filters' choices; the tables are the Rust side's (Explore).
import {signal, Storage} from 'nsh';
import {Explore} from 'lumtub-native';
import {keep} from './keep';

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
    .then(() => keep(KEY, Explore.stored(exploreRegion(), exploreLanguage())));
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
  const kept = Explore.kept(raw ?? '');
  exploreRegion.set(kept.region);
  exploreLanguage.set(kept.language);
}

const FORMATS = Explore.formats(false);
const VIEWS = Explore.views(false);
const FAITH_FORMATS = Explore.formats(true);
const FAITH_VIEWS = Explore.views(true);

/** The types a zone offers: its own list in Religion & faith. */
export function formatsOf(faith: boolean) {
  return faith ? FAITH_FORMATS : FORMATS;
}

/** The viewpoints a zone offers: its own list in Religion & faith. */
export function viewsOf(faith: boolean) {
  return faith ? FAITH_VIEWS : VIEWS;
}

/** How sharp the videos are. */
export const QUALITIES = Explore.qualities();

/** The Type, Viewpoint and Quality picked and whether only videos from
 * before generative AI are asked for; each resets with the app. */
export const exploreFormat = signal('Any');
export const exploreView = signal('Any');
export const exploreQuality = signal('any');
export const exploreBeforeAi = signal(false);
