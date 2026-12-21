// Whether the controls are nsh-m3's Material 3 ones: while the Legacy look
// (no skin) is in use. appearance.ts sets it; the wrappers in this folder
// read it, so a page never chooses between the two.
import {signal} from 'nsh';

export const m3Look = signal(false);

/** The keyboard focus ring of an nsh-m3 control, which has only a wash;
 * `ring` keeps 3:1 against the page in every palette. */
export const M3_RING = 'focus-visible:ring-2 focus-visible:ring-ring';
