import {signal} from 'nsh';

/** The width each part of the app had when it was last laid out. */
const widths = new Map<string, number>();

/** The width of [part], for a layout that depends on it: from the start the
 * one it had the last time it was shown, so that a page opened again is
 * built once and not a second time when it is measured. 0 the first time. */
export function measuredWidth(part: string) {
  const width = signal(widths.get(part) ?? 0);
  return {
    width: () => width(),
    measure: (value: number) => {
      widths.set(part, value);
      width.set(value);
    },
  };
}
