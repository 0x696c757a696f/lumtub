// When a scheduled stream or premiere starts, as the Flutter app words it
// (lib/ui/upcoming_card.dart `startsIn`, lib/ui/common.dart `formatDate` and
// `formatScheduledStart`). Which units a countdown names is
// `Schedule.startsIn` (schedule.rs).
import {Schedule} from 'lumtub-native';
import {tr} from './l10n';

/** The day of [at] in numbers (`formatDate`). */
export const dayOf = (at: Date): string =>
  tr('{1}/{2}/{0}', at.getFullYear(), at.getMonth() + 1, at.getDate());

const two = (n: number) => String(n).padStart(2, '0');

/** The time of [at] on a 24-hour clock (`formatHourMinute`). */
export const timeOf = (at: Date): string =>
  `${two(at.getHours())}:${two(at.getMinutes())}`;

/** [seconds] since 1970 as a local day and time (`formatScheduledStart`). */
export function startOf(seconds: number): string {
  const at = new Date(seconds * 1000);
  return `${dayOf(at)} ${timeOf(at)}`;
}

/** How long until a stream starts, [left] seconds from now (none when not
 * known), as the card's headline (`startsIn`). */
export function startsIn(left: number | undefined): string {
  const {text, values} = Schedule.startsIn(left);
  return tr(text, ...values);
}
