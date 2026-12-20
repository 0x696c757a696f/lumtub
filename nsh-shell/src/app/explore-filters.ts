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

function save(): void {
  void Storage.setItem(
    KEY,
    JSON.stringify({region: exploreRegion(), language: exploreLanguage()}),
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
