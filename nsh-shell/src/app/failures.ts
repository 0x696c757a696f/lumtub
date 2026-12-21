// The text of a video that did not play, as the Flutter app words it
// (`PlaybackFailure.message`); the watch page shows it.
import {Failures, type PlaybackFailure} from 'lumtub-native';
import {trMessage} from './l10n';

/** Why a video did not play, from the [messages] of the player and yt-dlp. */
export function whyNotPlayed(
  messages: string[],
  signedIn: boolean,
  postQuantum = false,
  tried: string[] = [],
  disabled = '',
): PlaybackFailure {
  return Failures.playback(messages, signedIn, postQuantum, tried, disabled);
}

/** The words for [failure]: the cause, the servers also tried, then the
 * detail line. */
export function failureText(failure: PlaybackFailure): string {
  const reason = failure.reason ? trMessage(failure.reason) : '';
  const also = failure.also ? trMessage(failure.also) : '';
  if (!reason) return `${failure.detail}${also}`;
  return `${reason}${also}${failure.detail ? `\n${failure.detail}` : ''}`;
}
