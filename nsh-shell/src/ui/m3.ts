// Whether the controls are nsh-m3's Material 3 ones: while the Legacy look
// (no skin) is in use. appearance.ts sets it; the wrappers in this folder
// read it, so a page never chooses between the two.
import {signal} from 'nsh';

export const m3Look = signal(false);
