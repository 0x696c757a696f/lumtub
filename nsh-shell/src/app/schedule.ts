// When a scheduled stream or premiere starts, as the Flutter app words it
// (lib/ui/upcoming_card.dart `startsIn`, lib/ui/common.dart
// `formatScheduledStart`). Which units a countdown names is
// `Schedule.startsIn` (schedule.rs); the dates, numbers, units and lists are
// the language's own, from `Intl`.
import {locale} from 'nsh';
import {Schedule} from 'lumtub-native';
import {tr} from './l10n';

/** [seconds] since 1970 as a local day and time (`formatScheduledStart`). */
export function startOf(seconds: number): string {
  return new Intl.DateTimeFormat(locale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(seconds * 1000));
}

/** How long until a stream starts, [left] seconds from now (none when not
 * known), as the card's headline (`startsIn`). */
export function startsIn(left: number | undefined): string {
  const spans = Schedule.startsIn(left);
  if (spans.length === 0) return tr('Starting soon');
  const units = spans.map(span =>
    new Intl.NumberFormat(locale(), {
      style: 'unit',
      unit: span.unit,
      unitDisplay: 'short',
    }).format(span.value),
  );
  return tr(
    'Starts in {0}',
    new Intl.ListFormat(locale(), {type: 'unit', style: 'narrow'}).format(
      units,
    ),
  );
}
