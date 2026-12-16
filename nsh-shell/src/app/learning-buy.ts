// Buying the learning pack (lib/ui/learning/learning_page.dart: the price,
// the shops, the trial's words, `showLearningLocked`): what it costs and
// where to buy it, and the dialogs that sell and unlock it, one at a time.
import {openUrl, signal} from 'nsh';
import {LearningBuy, type LearningState} from 'lumtub-native';
import {language, tr} from './l10n';

/** Who the contact for orders, refunds and questions is. */
export const CONTACT = '7poad30n5@mozmail.com';

/** The pack as a one-off item on Afdian (Alipay, WeChat). */
const AFDIAN_ITEM = 'https://afdian.com/item/1257acd0e5cc11f1a9d05254001e7c00';
/** The two-person pack: one order, two codes of their own. */
const AFDIAN_DUO = 'https://afdian.com/item/d54d9db8eb7511f1a75152540025c377';
/** The same on Ko-fi (card, PayPal); while the pre-sale runs, the shop's
 * discount link, which takes the early bird code to it too. */
const KOFI_DUO = 'https://ko-fi.com/0x696c757a696f/link/ACTUAL25';

/** The price, and the pre-sale price while it runs (`learningPresale`). */
const PRICE = {euro: '€16', yuan: '¥89'};
const PRESALE = {euro: '€12', yuan: '¥69'};
export const DUO_YUAN = '¥118';
export const DUO_EURO = '€19.50';
/** The last day of the pre-sale price: through the Christmas and New Year holidays. */
const PRESALE_ENDS = new Date(2027, 0, 3);

const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

const chinese = () => language().startsWith('zh');

/** A price as shown: in yuan too for a Chinese interface. */
export const shown = (price: {euro: string; yuan: string}) =>
  chinese() ? `${price.yuan} / ${price.euro}` : price.euro;
export {PRICE, PRESALE};

/** "until 3 January" while the pre-sale runs, else none. */
export function presaleDeadline(): string | undefined {
  if (Date.now() > PRESALE_ENDS.getTime() + 86400000) return undefined;
  const day = chinese()
    ? `${PRESALE_ENDS.getMonth() + 1} 月 ${PRESALE_ENDS.getDate()} 日`
    : `${PRESALE_ENDS.getDate()} ${MONTHS[PRESALE_ENDS.getMonth()]}`;
  return tr('Pre-sale price until {0}', day);
}

/** The price in one line (`learningPriceLine`). */
export function priceLine(): string {
  return tr(
    'Pre-sale price {0}, paid once ({1} after launch; nothing more to pay then)',
    shown(PRESALE),
    shown(PRICE),
  );
}

/** Where the free trial stands: the free lookups left, or today's after it. */
export function trialLine(s: LearningState): string {
  return s.inTrial
    ? tr(
        'Free trial: everything on for {0} more word lookups, then {1} a day. Buy once to keep it all.',
        s.trialTotalLeft,
        TRIAL_PER_DAY,
      )
    : tr(
        'Trial over. Free today: {0} of {1} word lookups left. Buy once to turn everything back on.',
        s.trialLeft,
        TRIAL_PER_DAY,
      );
}

/** The free lookups a day after the trial. */
export const TRIAL_PER_DAY = 3;

/** What the learning pack unlocks, in one paragraph. */
export const packFeatures = () =>
  tr(
    'The learning pack gives offline dictionaries for nine languages, unlimited word lookups, pinyin and kana above subtitles, harder words highlighted, words read aloud, the vocabulary book with the line and its sound, Anki export and the four-step video study, on up to 5 devices, with one payment and no subscription.',
  );

/** The card checkout, asked once a run; empty while card payments are
 * closed and only Afdian is offered. */
let checkout: Promise<string> | undefined;
export const cardCheckout = (): Promise<string> =>
  (checkout ??= LearningBuy.cardCheckout());

/** Opens the card checkout, or Afdian while there is none. */
export async function buyByCard(): Promise<void> {
  await openUrl((await cardCheckout()) || AFDIAN_ITEM);
}

/** Opens the checkout the interface's language suggests: Afdian for
 * Chinese, the card shops otherwise. */
export const buyLearningPack = (): Promise<void> =>
  chinese() ? openUrl(AFDIAN_ITEM).then(() => undefined) : buyByCard();

export const buyAfdian = (): Promise<void> =>
  openUrl(AFDIAN_ITEM).then(() => undefined);
export const buyDuo = (afdian: boolean): Promise<void> =>
  openUrl(afdian ? AFDIAN_DUO : KOFI_DUO).then(() => undefined);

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
