// The Explore page's zones as the user arranged them; the table, the
// arrangement and what is kept of it are the Rust side's (ExploreZones).
import {signal, Storage} from 'nsh';
import {
  type ExploreSub,
  type ExploreZone as NativeZone,
  ExploreZones,
} from 'lumtub-native';
import type {IconName} from '../ui';
import {exploreLanguage, exploreRegion} from './explore-filters';
import {language} from './l10n';
import {keep} from './keep';

/** A part of the Explore page (`ExploreSection`). */
export type ExploreSectionId =
  | 'popular'
  | 'live'
  | 'faith'
  | 'faithStudy'
  | 'faithArts'
  | 'faithLive'
  | 'humanities'
  | 'socialSciences'
  | 'naturalSciences'
  | 'engineering'
  | 'medicine'
  | 'frontier'
  | 'academicLive';

export type {ExploreSub};

export type ExploreZone = Omit<NativeZone, 'icon' | 'opens'> & {
  icon: IconName;
  opens: ExploreSectionId | '';
};

export const {
  railMin: RAIL_MIN,
  railMax: RAIL_MAX,
  maxName: MAX_ZONE_NAME,
} = ExploreZones.limits();

const TABS = ExploreZones.tabGroups() as ExploreSectionId[][];

const KEY = 'exploreZones';

/** The zone column's width. */
export const railWidth = signal(ExploreZones.railWidth());

/** Changes with the arrangement; the lists read are kept until then, so a
 * zone stays the same object. */
const arranged = signal(0);
const lists = new Map<string, ExploreZone[]>();

function changed(stored: string): void {
  void keep(KEY, stored);
  lists.clear();
  arranged.set(arranged() + 1);
}

const chinese = () => language().startsWith('zh');

export function sectionLabel(section: ExploreSectionId): string {
  return ExploreZones.sectionLabel(section);
}

/** Shows streams rather than videos. */
export function isLive(section: ExploreSectionId): boolean {
  return ExploreZones.isLive(section);
}

/** The tabs [section] is one of, shown as a row above its zones; null for
 * the video and live halves. */
export function tabsOf(section: ExploreSectionId): ExploreSectionId[] | null {
  return TABS.find(group => group.includes(section)) ?? null;
}

/** [section]'s zones in the user's order, the hidden ones left out unless
 * [keepHidden]. */
export function zonesFor(
  section: ExploreSectionId,
  keepHidden = false,
): ExploreZone[] {
  arranged();
  const key = `${section} ${chinese()} ${keepHidden}`;
  let list = lists.get(key);
  if (!list) {
    list = ExploreZones.zones(section, chinese(), keepHidden) as ExploreZone[];
    lists.set(key, list);
  }
  return list;
}

/** [section]'s zones in their first order. */
export function defaultZones(section: ExploreSectionId): ExploreZone[] {
  return ExploreZones.defaults(section, chinese()) as ExploreZone[];
}

export function isHidden(
  section: ExploreSectionId,
  zone: ExploreZone,
): boolean {
  return ExploreZones.isHidden(section, zone.key);
}

/** The searches of the mixed "All", in a random order. */
export function mixQueries(section: ExploreSectionId): string[] {
  arranged();
  return ExploreZones.mix(
    section,
    chinese(),
    exploreRegion(),
    exploreLanguage(),
    language(),
  );
}

/** Adds a zone of the user's own. */
export function addZone(zone: {
  label: string;
  query: string;
  section: ExploreSectionId;
}): void {
  changed(ExploreZones.add(zone.section, zone.label, zone.query));
}

/** Deletes the user's zone [label] of [section]. */
export function removeZone(section: ExploreSectionId, label: string): void {
  changed(ExploreZones.remove(section, label));
}

/** Keeps [section]'s zones in [keys]' order with [hide] hidden. */
export function arrangeZones(
  section: ExploreSectionId,
  keys: string[],
  hide: string[],
): void {
  changed(ExploreZones.arrange(section, keys, hide));
}

export function useRailWidth(width: number): void {
  const stored = ExploreZones.setRailWidth(width);
  railWidth.set(ExploreZones.railWidth());
  void keep(KEY, stored);
}

/** Reads the kept zones. */
export async function startExploreZones(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  ExploreZones.start(raw ?? '');
  railWidth.set(ExploreZones.railWidth());
  lists.clear();
  arranged.set(arranged() + 1);
}
