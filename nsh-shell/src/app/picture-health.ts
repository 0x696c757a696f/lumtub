// The quality automatic playback is lowered to for this run after frames
// kept dropping (lib/app/picture_health.dart `_droppedCap`); 0 while it is
// not. Choosing Auto again lifts it.
import {signal} from 'nsh';

export const droppedCap = signal(0);
