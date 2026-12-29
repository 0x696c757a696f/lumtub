// Titles in lists translated (Translate titles in lists): each title on
// screen is handed to the Rust queue, which asks for it once it stays and
// says when its translation came; only that title's views change.
import {cleanup, effect, type Signal, signal, untracked} from 'nsh';
import {Church, Titles, Translate, type VideoSummary} from 'lumtub-native';
import {
  chineseAsOne,
  incognito,
  neverTranslate,
  titleTranslation,
  translationConfig,
} from './preferences';
import {answered, immersiveTarget} from './translation';

const TAKE_EVERY = 300;
const shown = new Map<string, {views: number; translation: Signal<string>}>();
let timer: ReturnType<typeof setInterval> | undefined;

function take(): void {
  const came = Titles.take();
  for (const text of came)
    shown.get(text)?.translation.set(Titles.lookup(text));
  // A service may have begun or stopped refusing.
  if (came.length > 0) answered();
  if (Titles.waiting() === 0 && timer !== undefined) {
    clearInterval(timer);
    timer = undefined;
  }
}

function follow(): void {
  if (timer === undefined && Titles.waiting() > 0)
    timer = setInterval(take, TAKE_EVERY);
}

/** Hands the queue the service, target and languages left alone of
 * immersive translation, so list titles follow the same settings. */
export function followTitleSettings(): void {
  // Incognito keeps translations in memory only.
  effect(() => Translate.keepOnDisk(!incognito()));
  effect(() => {
    const target = immersiveTarget();
    const kept = neverTranslate();
    const setup = [
      target,
      chineseAsOne(),
      JSON.stringify(translationConfig()),
      ...kept,
    ].join('|');
    Titles.configure(
      titleTranslation() !== 'off',
      target,
      kept,
      chineseAsOne(),
      setup,
    );
    for (const [text, title] of shown)
      title.translation.set(Titles.lookup(text));
    follow();
  });
}

/** The translation of [text] to show while it is on screen, in the Church's
 * wording when [video] (the one it titles) is Catholic; empty while there
 * is none. Call while a view is made. */
export function translatedTitle(
  text: () => string,
  video?: () => VideoSummary,
): () => string {
  const value = signal('');
  effect(() => {
    const title = text();
    let entry = shown.get(title);
    if (!entry) {
      entry = {views: 0, translation: signal(Titles.lookup(title))};
      shown.set(title, entry);
    }
    entry.views++;
    const held = entry;
    Titles.listen(title);
    follow();
    effect(() => {
      const translation = held.translation();
      const of = video?.();
      const target = immersiveTarget();
      untracked(() =>
        value.set(
          translation && of
            ? Church.title(
                translation,
                target,
                title,
                of.channel,
                of.channelId,
                of.id,
              )
            : translation,
        ),
      );
    });
    cleanup(() => {
      Titles.unlisten(title);
      if (--held.views === 0) shown.delete(title);
    });
  });
  return value;
}
