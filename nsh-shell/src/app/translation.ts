// What the translation choices come to: the target language, and each
// language's name in the interface language.
import { Languages, Translate } from "lumtub-native";
import { language } from "./l10n";
import { immersiveLanguage, translateLanguage } from "./preferences";

/** Every language text can be translated into. */
export const TRANSLATION_LANGUAGES = Translate.languages();

/** The language every translation goes into (`translateTarget`). */
export function translateTarget(): string {
  return translateLanguage() || Translate.ofTag(language());
}

/** The language immersive translation goes into. */
export function immersiveTarget(): string {
  return immersiveLanguage() || translateTarget();
}

/** The name of the language [code] names, in the interface language. */
export function languageLabel(code: string): string {
  const youtube = TRANSLATION_LANGUAGES.find((l) => l.code === code)?.youtube ?? code;
  return Languages.names(language(), [youtube])[0] || code;
}

/** Every language's name, in the order of [TRANSLATION_LANGUAGES]. */
export function languageLabels(): string[] {
  return Languages.names(
    language(),
    TRANSLATION_LANGUAGES.map((l) => l.youtube),
  ).map((name, i) => name || TRANSLATION_LANGUAGES[i].code);
}
