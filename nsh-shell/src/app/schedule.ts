// When a scheduled stream or premiere starts, as the Flutter app words it
// (lib/ui/upcoming_card.dart `startsIn`, lib/ui/common.dart
// `formatScheduledStart`).
import {tr} from './l10n';

/** [seconds] since 1970 as a local day and time (`formatScheduledStart`). */
export function startOf(seconds: number): string {
  const date = new Date(seconds * 1000);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${tr('{1}/{2}/{0}', date.getFullYear(), date.getMonth() + 1, date.getDate())} ${two(date.getHours())}:${two(date.getMinutes())}`;
}

/** How long until a stream starts, [left] seconds from now (none when not
 * known), as the card's headline (`startsIn`). */
export function startsIn(left: number | undefined): string {
  if (left == null || left < 1) return tr('Starting soon');
  const total = Math.floor(left);
  const days = Math.floor(total / 86_400);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor(total / 60) % 60;
  const seconds = total % 60;
  if (days > 0) return tr('Starts in {0} d {1} h', days, hours % 24);
  if (hours > 0) return tr('Starts in {0} h {1} min', hours, minutes);
  if (minutes > 0) return tr('Starts in {0} min {1} s', minutes, seconds);
  return tr('Starts in {0} s', seconds);
}
