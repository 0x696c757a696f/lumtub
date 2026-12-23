// Storage entries the devices share (sync.ts): keeping one tells the sync.
import {Storage} from 'nsh';
import {LearningSync} from 'lumtub-native';

/** Keeps [value] as the entry [key]. */
export async function keep(key: string, value: string): Promise<void> {
  await Storage.setItem(key, value);
  LearningSync.touched();
}
