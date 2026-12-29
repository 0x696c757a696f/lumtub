// What the translation choices come to: the target language, and each
// language's name in the interface language.
import {computed, signal} from 'nsh';
import {Languages, Translate} from 'lumtub-native';
import {language, trMessage} from './l10n';
import {
  immersiveLanguage,
  translateLanguage,
  translationConfig,
} from './preferences';

/** Every language text can be translated into. */
export const TRANSLATION_LANGUAGES = Translate.languages();

/** The language every translation goes into (`translateTarget`). */
export function translateTarget(): string {
  return translateLanguage() || Translate.ofTag(language());
}

/** How many translations have come back, for [standIn]. */
const answers = signal(0);

/** `Translate.translateForeign`, after which [standIn] is looked at again. */
export async function translateForeign(
  ...asked: Parameters<typeof Translate.translateForeign>
): Promise<string> {
  try {
    return await Translate.translateForeign(...asked);
  } finally {
    answered();
  }
}

/** A service was asked: [standIn] is looked at again. */
export function answered(): void {
  answers.update(n => n + 1);
}

/** Which service translates while the one chosen refuses, as a sentence;
 * empty while it answers (`standInNotice`). */
export const standIn = computed(() => {
  answers();
  translationConfig();
  return trMessage(Translate.standIn() ?? '');
});

/** The language immersive translation goes into. */
export function immersiveTarget(): string {
  return immersiveLanguage() || translateTarget();
}

/** The name of the language [code] names, in the interface language. */
export function languageLabel(code: string): string {
  const youtube =
    TRANSLATION_LANGUAGES.find(l => l.code === code)?.youtube ?? code;
  return Languages.names(language(), [youtube])[0] || code;
}

/** Every language's name, in the order of [TRANSLATION_LANGUAGES]. */
export function languageLabels(): string[] {
  return Languages.names(
    language(),
    TRANSLATION_LANGUAGES.map(l => l.youtube),
  ).map((name, i) => name || TRANSLATION_LANGUAGES[i].code);
}
