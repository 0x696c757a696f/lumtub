// How long ago something happened, as the Flutter app says it
// (lib/ui/common.dart `formatAgo`).
import {tr} from './l10n';

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
export const DAY = 24 * HOUR;

/** [at] (milliseconds since 1970) as "3 days ago", "Just now". */
export function formatAgo(at: number, now: number = Date.now()): string {
  const age = Math.max(0, now - at);
  const days = Math.floor(age / DAY);
  const [count, one, many] =
    age < MINUTE
      ? [0, '', '']
      : age < HOUR
        ? [Math.floor(age / MINUTE), '1 minute ago', '{0} minutes ago']
        : days < 1
          ? [Math.floor(age / HOUR), '1 hour ago', '{0} hours ago']
          : days < 7
            ? [days, '1 day ago', '{0} days ago']
            : days < 30
              ? [Math.floor(days / 7), '1 week ago', '{0} weeks ago']
              : days < 365
                ? [Math.floor(days / 30), '1 month ago', '{0} months ago']
                : [Math.floor(days / 365), '1 year ago', '{0} years ago'];
  if (count === 0) return tr('Just now');
  return count === 1 ? tr(one) : tr(many, count);
}
