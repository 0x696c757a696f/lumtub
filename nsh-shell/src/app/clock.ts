const two = (n: number) => String(n).padStart(2, '0');

/** [seconds] as m:ss, or h:mm:ss from an hour on. */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

/** The moment a line, a part or a note is at, [seconds] into its video, as
 * [clock] but mm:ss, so the times of a list line up (`formatClock`). */
export function clockAt(seconds: number): string {
  const text = clock(Math.floor(seconds));
  return text.length < 5 ? `0${text}` : text;
}

/** The moment at [ms] into a video, as [clock] writes it, never one that is
 * still to come. */
export const clockOf = (ms: number) => clock(Math.floor(ms / 1000));
