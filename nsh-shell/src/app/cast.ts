// The one cast session (lib/cast/cast_controller.dart) and what casting
// does around it (lib/ui/cast_ui.dart `castTo`, `stopCasting`): the Rust
// side polls the device, and the page takes its state once a second while
// a video is cast. An AirPlay receiver that wants its PIN is paired first
// (`_pairAirPlay`).
import {signal} from 'nsh';
import {Cast, type CastDevice, type CastSession} from 'lumtub-native';
import {tr, trMessage} from './l10n';
import {castFormats, castMaxHeight} from './preferences';
import {say} from './say';

/** How often the session is taken, in milliseconds. */
const TAKE_EVERY = 1000;

const NONE: CastSession = {
  active: false,
  device: '',
  protocol: '',
  title: '',
  video: '',
  state: 'stopped',
  position: 0,
  duration: 0,
};

/** What the device reports of the video being cast. */
export const castSession = signal<CastSession>(NONE);
let timer: ReturnType<typeof setInterval> | undefined;

/** The video playing, which casting takes over. */
export interface CastVideo {
  id: string;
  title: string;
  live: boolean;
  /** Where the video is now, in seconds. */
  position: number;
  /** The video's place for its subtitles (`Playable.source`), the first
   * and the second one shown in the player (`Playable.subtitles` places, -1
   * for none), and the language cast with them. */
  source: number;
  subtitle: number;
  second: number;
  language: string;
  /** Pauses the local player. */
  pause: () => void;
  /** Moves the local player to a position, in seconds. */
  seek: (seconds: number) => void;
}

function take(): void {
  const now = Cast.take();
  castSession.set(now);
  if (now.notice) say(trMessage(now.notice));
  if (!now.active && timer) {
    clearInterval(timer);
    timer = undefined;
  }
}

/** The receiver asking for the PIN it shows, and what takes the answer: the
 * PIN, nothing when given up. */
export const pinAsked = signal<{
  name: string;
  answer: (pin?: string) => void;
} | null>(null);

/** Has [device] show a PIN and pairs with the one typed in; false when the
 * user gave up or the device would not pair. */
async function pair(device: CastDevice): Promise<boolean> {
  const fail = (e: unknown) => say(tr('Pairing failed: {0}', trMessage(e)));
  let pairing: number;
  try {
    pairing = await Cast.pairStart(device.id);
  } catch (e: unknown) {
    fail(e);
    return false;
  }
  for (;;) {
    const pin = await new Promise<string | undefined>(answer =>
      pinAsked.set({name: device.name, answer}),
    );
    if (pin == null) return false;
    try {
      await Cast.pairFinish(device.id, pairing, pin);
      return true;
    } catch (e: unknown) {
      fail(e);
      // The PIN is used up either way; the TV shows a new one.
      try {
        pairing = await Cast.pairStart(device.id);
      } catch (again: unknown) {
        fail(again);
        return false;
      }
    }
  }
}

/** Pauses the local player, hands [video] to [device] at its position and
 * says what went wrong in a short message. */
export async function castTo(
  device: CastDevice,
  video: CastVideo,
): Promise<void> {
  const start = () => {
    say(tr('Casting to {0}…', device.name));
    return Cast.start(
      device.id,
      video.id,
      video.title,
      video.position,
      video.live,
      castMaxHeight(),
      castFormats()[device.id] ?? '',
      video.source,
      video.subtitle,
      video.second,
      video.language,
    );
  };
  try {
    if (!(await start())) {
      say('');
      if (!(await pair(device))) return;
      if (!(await start())) throw new Error('PIN needed');
    }
  } catch (e: unknown) {
    say(tr('Cannot cast: {0}', trMessage(e)));
    return;
  }
  say('');
  video.pause();
  take();
  timer ??= setInterval(take, TAKE_EVERY);
}

/** Ends casting; the local player waits where the device stopped. */
export async function stopCasting(
  seek: (seconds: number) => void,
): Promise<void> {
  const at = await Cast.stop();
  take();
  if (at !== null) seek(at);
}

/** Stops casting when it is of another video than [id], as playing a new
 * video does. */
export function leaveCast(id: string): void {
  if (castSession().active && castSession().video !== id)
    void Cast.stop().then(take);
}
