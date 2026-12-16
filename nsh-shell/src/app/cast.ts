// The one cast session (lib/cast/cast_controller.dart) and what casting
// does around it (lib/ui/cast_ui.dart `castTo`, `stopCasting`): the Rust
// side polls the device, and the page takes its state once a second while
// a video is cast.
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

/** Pauses the local player, hands [video] to [device] at its position and
 * says what went wrong in a short message. */
export async function castTo(
  device: CastDevice,
  video: CastVideo,
): Promise<void> {
  say(tr('Casting to {0}…', device.name));
  try {
    await Cast.start(
      device.id,
      video.id,
      video.title,
      video.position,
      video.live,
      castMaxHeight(),
      castFormats()[device.id] ?? '',
    );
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
