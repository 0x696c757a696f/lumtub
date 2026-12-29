// The back swipe over a pushed page, told to the page stack so it can draw
// the page under the one the finger moves.
import {type AnimatedValue, signal} from 'nsh';

/** The finger's way across, while a swipe shows the page underneath. */
export const pageSwipe = signal<AnimatedValue | undefined>(undefined);
