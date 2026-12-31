/** Room round a text for its shadow, which reaches [reach] points past the
 * letters: macOS cuts a text at its box, and a glow would end in a square.
 * The margin takes the room back, so nothing moves. */
export function shadowRoom(reach: number) {
  return {padding: reach, margin: -reach};
}
