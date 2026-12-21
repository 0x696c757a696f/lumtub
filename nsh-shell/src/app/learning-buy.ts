// Buying the learning pack (lib/ui/learning/learning_page.dart: the price,
// the shops, the trial's words, `showLearningLocked`): what it costs and
// where to buy it, and the dialogs that sell and unlock it, one at a time.
import {openUrl, signal} from 'nsh';
import {LearningBuy, type LearningState} from 'lumtub-native';
import {language, tr} from './l10n';
import {clockOffset} from './learning-study';

/** What the pack costs in the interface's language. */
const offer = () => LearningBuy.offer(language());

/** Who the contact for orders, refunds and questions is. */
export const contact = (): string => offer().contact;
export const price = (): string => offer().price;
export const presalePrice = (): string => offer().presale;
export const duoYuan = (): string => offer().duoYuan;
export const duoEuro = (): string => offer().duoEuro;
/** The free lookups a day after the trial. */
export const trialPerDay = (): number => offer().trialPerDay;

/** "until 3 January" while the pre-sale runs, else none. */
export function presaleDeadline(): string | undefined {
  const day = LearningBuy.presaleDeadline(language(), clockOffset());
  return day == null ? undefined : tr('Pre-sale price until {0}', day);
}

/** The price in one line (`learningPriceLine`). */
export function priceLine(): string {
  return tr(
    'Pre-sale price {0}, paid once ({1} after launch; nothing more to pay then)',
    presalePrice(),
    price(),
  );
}

/** Where the free trial stands: the free lookups left, or today's after it. */
export function trialLine(s: LearningState): string {
  return s.inTrial
    ? tr(
        'Free trial: everything on for {0} more word lookups, then {1} a day. Buy once to keep it all.',
        s.trialTotalLeft,
        trialPerDay(),
      )
    : tr(
        'Trial over. Free today: {0} of {1} word lookups left. Buy once to turn everything back on.',
        s.trialLeft,
        trialPerDay(),
      );
}

/** What the learning pack unlocks, in one paragraph. */
export const packFeatures = () =>
  tr(
    'The learning pack gives offline dictionaries for nine languages, unlimited word lookups, pinyin and kana above subtitles, harder words highlighted, words read aloud, the vocabulary book with the line and its sound, Anki export and the four-step video study, on up to 5 devices, with one payment and no subscription.',
  );

/** The card checkout; empty while card payments are closed and only Afdian
 * is offered. */
export const cardCheckout = (): Promise<string> => LearningBuy.cardCheckout();

async function open(shop: string): Promise<void> {
  await openUrl(await LearningBuy.shop(shop, language()));
}

/** Opens the card checkout, or Afdian while there is none. */
export const buyByCard = (): Promise<void> => open('card');
/** Opens the checkout the interface's language suggests. */
export const buyLearningPack = (): Promise<void> => open('suggested');
export const buyAfdian = (): Promise<void> => open('afdian');
export const buyDuo = (afdian: boolean): Promise<void> =>
  open(afdian ? 'duoAfdian' : 'duoKofi');

/** What the learner did in the trial, so buying reads as carrying on. */
export function soFar(s: LearningState): string | undefined {
  const looked = s.trialFree - s.trialTotalLeft;
  if (looked === 0 && s.wordsSaved === 0) return undefined;
  return s.wordsSaved > 0
    ? tr(
        'So far you looked up {0} words and saved {1}. Buy once and carry on where you are.',
        looked,
        s.wordsSaved,
      )
    : tr(
        'So far you looked up {0} words. Buy once and carry on where you are.',
        looked,
      );
}

/** The dialog the learning pages have open, if any. */
export type LearningDialog =
  | {name: 'locked'; title?: string; lead?: string}
  | {name: 'claim'}
  | {name: 'confirm'; source: string; order: string; consent: string}
  | {name: 'devices'; code: string}
  | {name: 'orders'}
  | {name: 'privacy'}
  | {name: 'sources'}
  | {name: 'known'}
  | {name: 'enter'};

export const learningDialog = signal<LearningDialog | undefined>(undefined);

/** Opens [dialog], or closes any with none. */
export const askLearning = (dialog?: LearningDialog): void =>
  learningDialog.set(dialog);

/** A paid feature was asked for after the free trial. */
export const showLocked = (title?: string, lead?: string): void =>
  askLearning({name: 'locked', title, lead});
