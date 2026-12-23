import {effect, signal} from 'nsh';

/** A list's `onRefresh` and `refreshing`: the ring shows for a pull only,
 * not for every load (`PullToRefresh`). */
export function pull(
  refresh: () => (() => void) | undefined,
  refreshing: () => boolean | undefined,
) {
  const pulled = signal(false);
  effect(() => {
    if (!refreshing()) pulled.set(false);
  });
  return {
    get onRefresh() {
      const run = refresh();
      return run && (() => (pulled.set(true), run()));
    },
    get refreshing() {
      return pulled() && !!refreshing();
    },
  };
}
