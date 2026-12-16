// The Explore page's zones as the user arranged them, kept across runs as
// the Flutter app keeps them (lib/app/explore_controller.dart,
// `exploreOrder`, `exploreHidden`, `exploreCustomTopics`,
// `exploreRailWidth`).
import {signal, Storage} from 'nsh';
import {
  SECTION_ZONES,
  type ExploreSectionId,
  type ExploreZone,
} from './explore-topics';

/** A zone the user added: its name, the words searched and its section
 * (`CustomTopic`). */
export interface CustomZone {
  label: string;
  query: string;
  section: ExploreSectionId;
}

type PerSection = Partial<Record<ExploreSectionId, string[]>>;

interface Kept {
  railWidth?: number;
  order?: PerSection;
  hidden?: PerSection;
  custom?: CustomZone[];
}

/** The zone column's narrowest and widest, in points (`TopicStrip.railWidth`). */
export const RAIL_MIN = 128;
export const RAIL_MAX = 360;
/** The longest name a zone of the user's may have. */
export const MAX_ZONE_NAME = 24;

/** The zone column's width (`exploreRailWidth`, 220 at first). */
export const railWidth = signal(220);
const order = signal<PerSection>({});
const hidden = signal<PerSection>({});
const custom = signal<CustomZone[]>([]);

const KEY = 'exploreZones';
const FAITH_VIDEOS: ExploreSectionId[] = ['faith', 'faithStudy', 'faithArts'];
const ACADEMIC_VIDEOS: ExploreSectionId[] = [
  'humanities',
  'socialSciences',
  'naturalSciences',
  'engineering',
  'medicine',
  'frontier',
];

/** Shows streams rather than videos. */
export function isLive(section: ExploreSectionId): boolean {
  return (
    section === 'live' || section === 'faithLive' || section === 'academicLive'
  );
}

/** The tabs [section] is one of, shown as a row above its zones; null for
 * the video and live halves (`ExploreSection.tabs`). */
export function tabsOf(section: ExploreSectionId): ExploreSectionId[] | null {
  if (section === 'faithLive' || section === 'academicLive') return [section];
  if (FAITH_VIDEOS.includes(section)) return FAITH_VIDEOS;
  if (ACADEMIC_VIDEOS.includes(section)) return ACADEMIC_VIDEOS;
  return null;
}

/** Names a zone in the saved order and hidden lists (`ExploreTopic.key`). */
export function zoneKey(zone: ExploreZone): string {
  return zone.custom ? `custom:${zone.label}` : zone.label;
}

/** [section]'s built-in zones, then the user's own, in their first order. */
export function allZones(section: ExploreSectionId): ExploreZone[] {
  const own = custom()
    .filter(c => c.section === section)
    .map(
      (c): ExploreZone => ({
        label: c.label,
        query: c.query,
        icon: 'bookmarkSimple',
        custom: true,
      }),
    );
  return [...SECTION_ZONES[section], ...own];
}

/** [section]'s zones in the user's order, the hidden ones left out, never
 * none (`arrangeTopics`). */
export function zonesFor(
  section: ExploreSectionId,
  keepHidden = false,
): ExploreZone[] {
  const all = allZones(section);
  const rank = new Map((order()[section] ?? []).map((key, i) => [key, i]));
  const sorted = all
    .map((zone, i) => ({zone, at: rank.get(zoneKey(zone)) ?? all.length + i}))
    .sort((a, b) => a.at - b.at)
    .map(z => z.zone);
  if (keepHidden) return sorted;
  const hide = new Set(hidden()[section] ?? []);
  const shown = sorted.filter(z => !hide.has(zoneKey(z)));
  return shown.length > 0 ? shown : sorted.slice(0, 1);
}

/** Whether [zone] of [section] is hidden. */
export function isHidden(
  section: ExploreSectionId,
  zone: ExploreZone,
): boolean {
  return (hidden()[section] ?? []).includes(zoneKey(zone));
}

function save(): void {
  const kept: Kept = {
    railWidth: railWidth(),
    order: order(),
    hidden: hidden(),
    custom: custom(),
  };
  void Storage.setItem(KEY, JSON.stringify(kept));
}

const without = (
  lists: PerSection,
  section: ExploreSectionId,
  key: string,
): PerSection => ({
  ...lists,
  [section]: (lists[section] ?? []).filter(k => k !== key),
});

/** Adds a zone of the user's own, shown even if one of its name was hidden. */
export function addZone(zone: CustomZone): void {
  custom.set([
    ...custom().filter(
      c => !(c.section === zone.section && c.label === zone.label),
    ),
    zone,
  ]);
  hidden.set(without(hidden(), zone.section, `custom:${zone.label}`));
  save();
}

/** Deletes the user's zone [label] of [section]. */
export function removeZone(section: ExploreSectionId, label: string): void {
  const key = `custom:${label}`;
  custom.set(
    custom().filter(c => !(c.section === section && c.label === label)),
  );
  order.set(without(order(), section, key));
  hidden.set(without(hidden(), section, key));
  save();
}

/** Keeps [section]'s zones in [keys]' order with [hide] hidden. */
export function arrangeZones(
  section: ExploreSectionId,
  keys: string[],
  hide: string[],
): void {
  order.set({...order(), [section]: keys});
  hidden.set({...hidden(), [section]: hide});
  save();
}

export function useRailWidth(width: number): void {
  railWidth.set(Math.round(Math.min(RAIL_MAX, Math.max(RAIL_MIN, width))));
  save();
}

/** Reads the kept zones. */
export async function startExploreZones(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let kept: Kept = {};
  try {
    kept = raw ? (JSON.parse(raw) as Kept) : {};
  } catch {
    kept = {};
  }
  if (typeof kept.railWidth === 'number')
    railWidth.set(Math.min(RAIL_MAX, Math.max(RAIL_MIN, kept.railWidth)));
  if (kept.order && typeof kept.order === 'object') order.set(kept.order);
  if (kept.hidden && typeof kept.hidden === 'object') hidden.set(kept.hidden);
  if (Array.isArray(kept.custom)) {
    custom.set(
      kept.custom.filter(
        c =>
          typeof c.label === 'string' &&
          c.label.trim() &&
          typeof c.query === 'string' &&
          c.section in SECTION_ZONES,
      ),
    );
  }
}
