// Selling the learning pack (lib/ui/learning/learning_pitch.dart, learning_page.dart:
// `_Pitch`, `claimPurchase`, `manageLicenseDevices`, `showLearningOrders`,
// `showLearningLocked`, learning_home.dart `_StatusCard`).
import {Clipboard, resource, signal, Text, View} from 'nsh';
import {Learning, LearningBuy} from 'lumtub-native';
import {isPhone, textGrowth} from '../app/form';
import {DATA_NOTICE, PRIVACY_EN, PRIVACY_ZH} from '../app/learning-notices';
import {language, tr} from '../app/l10n';
import {learningState, refreshLearning} from '../app/learning';
import {
  askLearning,
  buyAfdian,
  buyByCard,
  buyDuo,
  buyLearningPack,
  cardCheckout,
  contact,
  duoEuro,
  duoYuan,
  learningDialog,
  packFeatures,
  presaleDeadline,
  presalePrice,
  price,
  soFar,
  trialLine,
} from '../app/learning-buy';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {
  dismiss,
  Assurance,
  Button,
  display,
  Feature,
  type IconName,
  Modal,
  Panel,
  PitchDemo,
  PriceTag,
  space,
  Spinner,
  TextField,
  Tick,
  TrialBar,
  type,
  displayWeight,
} from '../ui';
import {KnownImportDialog} from './known-import';
import {LicenseDialog} from './learning-settings';
import {felt} from '../app/haptics';

const zh = () => language().startsWith('zh');

/** The price as a tag (`LearningPriceTag`). */
export function Price(props: {size?: number}) {
  return (
    <PriceTag
      size={props.size}
      pre={tr('Pre-sale')}
      price={presalePrice()}
      was={price()}
      once={tr('paid once, nothing more to pay after launch')}
      until={presaleDeadline()}
    />
  );
}

/** What stays free with or without the pack, as a row of calm chips. */
function FreeExtras() {
  const names = [
    tr('Pause after each line'),
    tr('Blur the translation'),
    tr('Loop this line'),
    tr('Record yourself'),
    tr('AI video overview'),
  ];
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        gap: space.sm,
      }}
    >
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('Free for everyone as well:')}
      </Text>
      <Each of={names}>
        {name => (
          <View
            class="bg-low border border-border rounded-(--radius)"
            style={{paddingHorizontal: space.sm, paddingVertical: 2}}
          >
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption - 1}}
            >
              {name()}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** The promise, the price, the trial and the ways to buy (`_PitchIntro`). */
function PitchIntro() {
  const s = () => learningState();
  const card = resource(
    () => 0,
    () => cardCheckout(),
  );
  const afdianFirst = () => zh() || !card();
  return (
    <View style={{gap: space.md}}>
      <Text
        class="text-primary"
        style={{fontSize: type.body, fontWeight: '700', letterSpacing: 0.4}}
      >
        {tr('Learning pack')}
      </Text>
      <Text
        role="header"
        class="text-foreground font-display"
        style={{
          fontSize: display.md,
          fontWeight: displayWeight('800'),
          lineHeight: 34,
        }}
      >
        {tr('Learn languages from the videos you love')}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.title - 2, lineHeight: 24}}
      >
        {tr(
          'Tap a word in the subtitles for its meaning, keep it with its line and sound, and review it just before you would forget it.',
        )}
      </Text>
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.lg}}>
        <Assurance text={tr('Paid once, no subscription')} />
        <Assurance text={tr('Up to 5 devices')} />
        <Assurance text={tr('No account')} />
        <Assurance text={tr('Works offline')} />
      </View>
      <View style={{paddingTop: space.md}}>
        <Price size={26} />
      </View>
      <Text class="text-foreground" style={{fontSize: type.body}}>
        {trialLine(s())}
      </Text>
      <If when={s().inTrial && s().trialTotalLeft < s().trialFree}>
        <TrialBar used={(s().trialFree - s().trialTotalLeft) / s().trialFree} />
      </If>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: space.sm,
          paddingTop: space.sm,
        }}
      >
        {/* The whole row on a phone. */}
        <View style={{width: isPhone() ? '100%' : undefined}}>
          <Button
            label={
              afdianFirst()
                ? tr('Buy on Afdian (Alipay, WeChat)')
                : tr('Buy on Ko-fi (card, PayPal)')
            }
            icon="sparkle"
            variant="primary"
            size="md"
            height={tv() ? 54 : undefined}
            onPress={() => void (afdianFirst() ? buyAfdian() : buyByCard())}
          />
        </View>
        <If when={card()}>
          <Button
            label={
              zh()
                ? tr('Buy on Ko-fi (card, PayPal)')
                : tr('Buy on Afdian (Alipay, WeChat)')
            }
            variant="secondary"
            size="md"
            onPress={() => void (zh() ? buyByCard() : buyAfdian())}
          />
        </If>
        <Button
          label={tr(
            'Two-person pack {0}',
            afdianFirst() ? duoYuan() : duoEuro(),
          )}
          variant="secondary"
          size="md"
          onPress={() => void buyDuo(afdianFirst())}
        />
      </View>
      <Button
        label={tr('I bought it: unlock')}
        variant="ghost"
        onPress={() => askLearning({name: 'claim'})}
      />
    </View>
  );
}

/** The pack's features: an icon, a title and a line each, in up to three columns. */
function PitchFeatures(props: {width: number}) {
  const features: [IconName, string, string][] = [
    [
      'handTap',
      tr('Tap any word in a subtitle'),
      tr(
        'Offline dictionaries for nine languages, Chinese meanings first; conjugated and inflected forms lead to their word.',
      ),
    ],
    [
      'textAa',
      tr('Readings above the words'),
      tr(
        'Pinyin above Chinese, kana above Japanese, romanization above Korean.',
      ),
    ],
    [
      'sparkle',
      tr('Harder words stand out'),
      tr(
        'English words above your level are highlighted, from middle school and CET-4 up to TOEFL, IELTS and GRE; Korean words show their level.',
      ),
    ],
    [
      'speakerHigh',
      tr('Hear it'),
      tr(
        "The word read aloud, or the line once more in the speaker's own voice.",
      ),
    ],
    [
      'bookOpenText',
      tr('A vocabulary book that remembers where'),
      tr(
        'Each word keeps its line, translation, video and moment: tap it to watch that moment again.',
      ),
    ],
    [
      'brain',
      tr('Review at the right time'),
      tr(
        'Words come back just before you would forget them, in the line they were said in, with its own sound.',
      ),
    ],
    [
      'cards',
      tr('Anki with the real sound'),
      tr(
        'Send words to Anki in one tap with the audio of the line, or save an Anki import file or CSV.',
      ),
    ],
    [
      'graduationCap',
      tr('Study a video in four steps'),
      tr(
        'Listen without subtitles, read along, shadow the hard lines, listen again.',
      ),
    ],
    [
      'cloudSlash',
      tr('Works offline'),
      tr(
        'Dictionaries live on your computer: lookups need no internet and send nothing anywhere.',
      ),
    ],
  ];
  const across = () => {
    if (textGrowth() > 1.4) return 1;
    if (tv()) return props.width > 820 ? 2 : 1;
    return props.width > 780 ? 3 : props.width > 480 ? 2 : 1;
  };
  const each = () => (props.width - (across() - 1) * space.xl) / across();
  return (
    <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.xl}}>
      <Each of={features}>
        {f => (
          <Feature
            icon={f()[0]}
            title={f()[1]}
            detail={f()[2]}
            width={each()}
          />
        )}
      </Each>
    </View>
  );
}

/** The learning pack, offered to someone who has not bought it: what it
 * does, shown on a sample line, then the price, the trial and the ways to
 * buy, then everything in it (`_Pitch`). */
export function Pitch(props: {width: number}) {
  const wide = () => props.width >= 820 && textGrowth() <= 1.4;
  const inner = () => props.width - space.xl * 2;
  const demo = () => (
    <PitchDemo
      source="TED-Ed  ·  4:12"
      word="engine"
      phonetic="/ˈendʒɪn/"
      meaning={tr('n. engine; driving force')}
      add={tr('Add to vocabulary book')}
      before="Curiosity is the "
      after=" of discovery."
    />
  );
  return (
    <Panel>
      <View style={{gap: space.xl}}>
        <View
          style={{
            flexDirection: wide() ? 'row' : 'column',
            alignItems: wide() ? 'center' : 'stretch',
            gap: space.xxl,
          }}
        >
          <View style={{flex: 5}}>
            <PitchIntro />
          </View>
          <View style={{flex: 4, alignItems: 'center'}}>{demo()}</View>
        </View>
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '600'}}
        >
          {tr('Everything in the pack')}
        </Text>
        <PitchFeatures width={inner()} />
        <View class="border-t border-border" />
        <FreeExtras />
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 19}}
        >
          {tr(
            'Chinese, English, Japanese, Korean, Spanish, French, German, Italian, Russian, Portuguese and Polish. One payment, up to 5 devices, no account, no subscription. Buying it keeps Lumtub alive.',
          )}
        </Text>
      </View>
    </Panel>
  );
}

/** One word of what the pack holds, in the status card. */
function Stat(props: {value: string; label: string}) {
  return (
    <View style={{gap: 2}}>
      <Text
        class="text-primary"
        style={{
          fontSize: display.sm,
          fontWeight: '700',
          fontVariant: ['tabular-nums'],
        }}
      >
        {props.value}
      </Text>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {props.label}
      </Text>
    </View>
  );
}

/** The other codes of a two-person pack, to pass on (`ShareCodesBox`). */
function ShareCodes(props: {codes: string[]}) {
  return (
    <View style={{gap: space.sm}}>
      <Text
        role="header"
        class="text-foreground"
        style={{fontSize: type.body, fontWeight: '700'}}
      >
        {tr('Code for the person sharing your pack')}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.caption, lineHeight: 19}}
      >
        {tr(
          'Your two-person pack has a second code. It is a license of its own, on up to 5 devices: send it to the friend you share with. They enter it under Learning › I bought it: unlock › Have a license code?',
        )}
      </Text>
      <Each of={props.codes}>
        {code => (
          <View
            class="bg-low border border-border rounded-(--radius)"
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              gap: space.sm,
              padding: space.sm,
            }}
          >
            <Text
              class="text-foreground font-mono select-text"
              style={{flex: 1, fontSize: type.caption}}
            >
              {code()}
            </Text>
            <Button
              label={tr('Copy')}
              icon="copy"
              variant="ghost"
              size="sm"
              onPress={felt(() => {
                void Clipboard.writeText(
                  tr(
                    'Here is your Lumtub learning pack code. In Lumtub, open Learning › I bought it: unlock › Have a license code? and paste it:\n{0}',
                    code(),
                  ),
                );
                say(tr('Code copied: send it to your friend'));
              })}
            />
          </View>
        )}
      </Each>
    </View>
  );
}

/** The learning pack once bought: what it holds and the devices it is on
 * (`_StatusCard`). */
export function StatusCard() {
  const s = () => learningState();
  const ready = () =>
    s().packs.filter(
      p =>
        p.state === 'ready' ||
        p.state === 'downloaded' ||
        p.state === 'loading',
    );
  return (
    <Panel
      title={tr('Learning pack')}
      trailing={
        <Button
          label={tr('Devices')}
          variant="ghost"
          onPress={() => askLearning({name: 'devices', code: ''})}
        />
      }
    >
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('Licensed to {0}', s().licenseName || '—')}
      </Text>
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.xxl}}>
        <Stat value={String(s().wordsSaved)} label={tr('Words saved')} />
        <Stat value={String(s().wordsWeek)} label={tr('Saved this week')} />
        <Stat value={String(ready().length)} label={tr('Dictionaries ready')} />
      </View>
      <If when={ready().length === 0}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 19}}
        >
          {tr(
            'How to use it: download a dictionary, turn on a Chinese, English or Japanese subtitle, then tap any word on the video or in the subtitle list. The video waits while the word is open. Everything stays on this device.',
          )}
        </Text>
      </If>
      <If when={s().shareCodes.length > 0}>
        <ShareCodes codes={s().shareCodes} />
      </If>
    </Panel>
  );
}

/** The paid feature was asked for after the free trial: what the pack
 * gives, its price and the ways to buy or unlock it (`showLearningLocked`). */
function LockedDialog(props: {title?: string; lead?: string}) {
  const s = () => learningState();
  const close = () => askLearning();
  return (
    <Modal
      as="panel"
      open
      title={props.title ?? tr('A learning pack feature')}
      width={528}
      onClose={close}
      actions={
        <>
          <Button
            label={tr('Later')}
            variant="ghost"
            onPress={() => dismiss(close)}
          />
          <Button
            label={tr('I bought it: unlock')}
            variant="ghost"
            onPress={() => askLearning({name: 'claim'})}
          />
          <Button
            label={tr('Buy the learning pack')}
            variant="primary"
            onPress={() => (close(), void buyLearningPack())}
          />
        </>
      }
    >
      <View style={{gap: space.sm}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.title - 2, fontWeight: '600'}}
        >
          {props.lead ??
            tr('The {0} free trial lookups are used up.', s().trialFree)}
        </Text>
        <If when={soFar(s())}>
          {line => (
            <Text class="text-foreground" style={{fontSize: type.body}}>
              {line()}
            </Text>
          )}
        </If>
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {packFeatures()}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            'Words you saved stay yours: you can still see them and export them as CSV.',
          )}
        </Text>
        <View style={{paddingTop: space.md}}>
          <Price size={20} />
        </View>
      </View>
    </Modal>
  );
}

/** A text of a notice, in a dialog that closes. */
function NoticeDialog(props: {title: string; text: string; width: number}) {
  return (
    <Modal
      as="panel"
      open
      title={props.title}
      width={props.width}
      onClose={() => askLearning()}
      actions={
        <Button
          label={tr('Close')}
          variant="ghost"
          onPress={() => dismiss(() => askLearning())}
        />
      }
    >
      <View>
        <Text
          class="text-foreground select-text"
          style={{fontSize: type.caption, lineHeight: 19}}
        >
          {props.text}
        </Text>
      </View>
    </Modal>
  );
}

/** Orders and refunds: how a code is recovered, what happens on a refund and
 * whom to write to (`showLearningOrders`). */
function OrdersDialog() {
  const text = [
    tr(
      'Lost your code, or a new computer: choose I bought it: unlock and enter the same order again. You get the same code; nothing is bought twice.',
    ),
    tr(
      'A code works on up to 5 devices. Remove one you no longer use under Learning › Devices; a reinstalled Lumtub counts as a new device.',
    ),
    tr(
      'Once the code is activated it keeps working without internet; Lumtub only checks now and then, when it can.',
    ),
    tr(
      'The learning pack is digital content: once it is activated, it is not refunded for a change of mind. If a problem in Lumtub keeps it from working and cannot be fixed, or you were charged by mistake, write to us with your order number and we will refund you. A refunded order stops its code; your vocabulary book stays on your computer and can still be exported.',
    ),
    tr('Orders, refunds and questions: {0}', contact()),
  ].join('\n\n');
  return (
    <NoticeDialog title={tr('Orders and refunds')} text={text} width={588} />
  );
}

/** The shops a purchase can be claimed from. */
const SOURCES = ['afdian', 'polar', 'kofi'] as const;
const sourceName = (id: (typeof SOURCES)[number]) =>
  ({afdian: tr('Afdian'), polar: 'Polar', kofi: 'Ko-fi'})[id];
/** The height of a shop's pill (`_LearningFilterPill`). */
const PILL = 36;

const consentText = () =>
  tr(
    'I ask for the learning pack to be supplied now, and I understand that once it is, I lose the 14-day right of withdrawal. This does not affect my rights if the pack does not work as described.',
  );

/** Unlocks a purchase: asks for the order number, and for the card shops
 * the email paid with too, and fetches the code from the license server
 * (`claimPurchase`). */
function ClaimDialog() {
  const source = signal<(typeof SOURCES)[number]>(zh() ? 'afdian' : 'kofi');
  const order = signal('');
  const email = signal('');
  const agreed = signal(false);
  const busy = signal(false);
  const error = signal('');
  const needsEmail = () => source() !== 'afdian';
  const claim = async () => {
    if (
      !order().trim() ||
      (needsEmail() && !email().trim()) ||
      !agreed() ||
      busy()
    )
      return;
    busy.set(true);
    error.set('');
    const answer = await LearningBuy.claim(source(), order(), email());
    busy.set(false);
    refreshLearning();
    if (answer.result === 'ok')
      return askLearning({
        name: 'confirm',
        source: source(),
        order: order().trim(),
        consent: answer.consent,
      });
    if (answer.result === 'devices')
      return askLearning({name: 'devices', code: answer.code});
    error.set(failure(answer.result, source()));
  };
  const label = () =>
    ({
      afdian: tr('Afdian order number'),
      polar: tr('Polar order ID'),
      kofi: tr('Ko-fi transaction ID'),
    })[source()];
  const help = () =>
    ({
      afdian: tr('Afdian › My orders › the order › Order number'),
      polar: tr('Shown on the page after paying'),
      kofi: tr('On the receipt Ko-fi emailed you'),
    })[source()];
  return (
    <Modal
      as="panel"
      open
      title={tr('Unlock your purchase')}
      width={508}
      onClose={() => askLearning()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            disabled={busy()}
            onPress={() => dismiss(() => askLearning())}
          />
          <Button
            label={tr('Unlock')}
            variant="primary"
            busy={busy()}
            disabled={!agreed()}
            onPress={() => void claim()}
          />
        </>
      }
    >
      <View style={{gap: space.md}}>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Each of={SOURCES}>
            {id => (
              <Button
                label={sourceName(id())}
                variant={source() === id() ? 'picked' : 'chip'}
                active={source() === id()}
                height={PILL}
                onPress={felt(() => {
                  if (busy()) return;
                  source.set(id());
                  error.set('');
                })}
              />
            )}
          </Each>
        </View>
        <TextField
          label={label()}
          help={!needsEmail() && error() ? undefined : help()}
          value={order()}
          error={needsEmail() ? undefined : error()}
          disabled={busy()}
          autoFocus
          onChange={t => order.set(t)}
          onSubmit={() => void claim()}
        />
        <If when={needsEmail()}>
          <TextField
            label={
              source() === 'polar'
                ? tr('Email you paid with on Polar')
                : tr('Email you paid with on Ko-fi')
            }
            email
            value={email()}
            error={error()}
            disabled={busy()}
            onChange={t => email.set(t)}
            onSubmit={() => void claim()}
          />
        </If>
        <Tick
          label={consentText()}
          checked={agreed()}
          disabled={busy()}
          onChange={on => agreed.set(on)}
        >
          <Text
            class="text-foreground"
            style={{
              flex: 1,
              fontSize: type.menu,
              lineHeight: 20,
              paddingStart: space.lg,
            }}
          >
            {consentText()}
          </Text>
        </Tick>
        <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
          <Button
            label={tr('Activation and privacy')}
            variant="ghost"
            size="sm"
            onPress={() => askLearning({name: 'privacy'})}
          />
          <Button
            label={tr('Have a license code? Enter it')}
            variant="ghost"
            size="sm"
            disabled={busy()}
            onPress={() => askLearning({name: 'enter'})}
          />
        </View>
      </View>
    </Modal>
  );
}

/** What went wrong with a claim, as the buyer reads it. */
function failure(result: string, source: string): string {
  if (result === 'busy')
    return tr('Too many tries. Wait a minute and try again.');
  if (result === 'revoked') {
    return learningState().lastRefunded
      ? tr(
          'This order was refunded, so the learning pack is off. Your vocabulary book stays on this device and can still be exported.',
        )
      : tr(
          'This code has been revoked because it was shared publicly. If you bought it, write to the author with your order number.',
        );
  }
  if (result === 'notFound') {
    return source === 'afdian'
      ? tr(
          'No paid order with this number was found. Copy the order number from your Afdian order page.',
        )
      : source === 'polar'
        ? tr(
            'No Polar order with this ID and email was found yet. Check both against the page shown after paying or your Polar receipt, or wait a minute and try again.',
          )
        : tr(
            'No Ko-fi purchase with this transaction ID and email was found yet. Check both against your Ko-fi receipt, or wait a minute and try again.',
          );
  }
  return tr(
    'Could not reach the license server. Check your connection, or ask for your code by message.',
  );
}

/** The record of the purchase and the consent, to keep: what EU law asks
 * the seller to give on a durable medium (`_showConfirmation`). */
function ConfirmDialog(props: {
  source: string;
  order: string;
  consent: string;
}) {
  const when = props.consent ? new Date(props.consent) : new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  const stamp = `${when.getFullYear()}-${two(when.getMonth() + 1)}-${two(when.getDate())} ${two(when.getHours())}:${two(when.getMinutes())}`;
  const record = [
    tr('Lumtub learning pack'),
    `${sourceName(props.source as (typeof SOURCES)[number])}: ${props.order}`,
    tr('Unlocked on {0}', stamp),
    tr('You agreed: {0}', consentText()),
    tr('License code: {0}', LearningBuy.code()),
    tr(
      'What it includes: unlimited word lookup in subtitles with offline dictionaries, readings above words, harder words highlighted, reading aloud, the vocabulary book with Anki export, the four-step video study, on up to 5 devices, with updates.',
    ),
    tr(
      'Lost the code? Unlock again with the same order. Orders, refunds and questions: {0}',
      contact(),
    ),
  ].join('\n');
  const kept = LearningBuy.keepRecord(props.order, record);
  return (
    <Modal
      as="panel"
      open
      title={tr('Unlocked')}
      width={528}
      onClose={() => askLearning()}
      actions={
        <>
          <Button
            label={tr('Copy')}
            variant="ghost"
            onPress={felt(() => void Clipboard.writeText(record))}
          />
          <Button
            label={tr('Done')}
            variant="primary"
            onPress={() => dismiss(() => askLearning())}
          />
        </>
      }
    >
      <View style={{gap: space.sm}}>
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {kept
            ? tr('This confirmation of your purchase was saved to {0}', kept)
            : tr('Keep this confirmation of your purchase:')}
        </Text>
        <View
          class="bg-low border border-border rounded-(--radius)"
          style={{padding: space.md}}
        >
          <Text
            class="text-foreground select-text"
            style={{fontSize: type.caption, lineHeight: 19}}
          >
            {record}
          </Text>
        </View>
        <If when={learningState().shareCodes.length > 0}>
          <ShareCodes codes={learningState().shareCodes} />
        </If>
      </View>
    </Modal>
  );
}

/** The devices a code is active on, with a way to remove each; for a code
 * that could not be activated here, removing one lets it activate here
 * (`manageLicenseDevices`). */
function DevicesDialog(props: {code: string}) {
  const pending = () => props.code !== '';
  const reached = resource(
    () => props.code,
    code => LearningBuy.loadDevices(code).then(ok => (refreshLearning(), ok)),
  );
  const busy = signal(false);
  const error = signal('');
  const offline = tr(
    'Could not reach the license server. Check your connection, or ask for your code by message.',
  );
  const s = () => learningState();
  const remove = async (id: string) => {
    busy.set(true);
    const ok = await LearningBuy.removeDevice(id, props.code);
    busy.set(false);
    refreshLearning();
    error.set(ok ? '' : offline);
  };
  const activate = async () => {
    busy.set(true);
    const result = await Learning.enterLicense(props.code);
    busy.set(false);
    refreshLearning();
    if (result === 'ok' || result === 'offline') return askLearning();
    error.set(
      result === 'devices'
        ? tr('Still on as many devices as it allows. Remove one first.')
        : tr(
            'This code has been revoked because it was shared publicly. If you bought it, write to the author with your order number.',
          ),
    );
  };
  const waiting = () => pending() && s().devices.length >= s().maxDevices;
  return (
    <Modal
      as="panel"
      open
      title={tr('Devices')}
      width={508}
      onClose={() => askLearning()}
      actions={
        <>
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(() => askLearning())}
          />
          <If when={pending()}>
            <Button
              label={tr('Activate here')}
              variant="primary"
              disabled={busy() || waiting()}
              onPress={() => void activate()}
            />
          </If>
        </>
      }
    >
      <View style={{gap: space.sm}}>
        <Text class="text-muted-foreground" style={{fontSize: type.body}}>
          {pending()
            ? tr(
                'This code is on {0} devices, the most it allows. Remove one you no longer use, then activate it here.',
                s().maxDevices,
              )
            : tr(
                "A code works on up to {0} devices. Only the kind of system is kept, never the computer's name.",
                s().maxDevices,
              )}
        </Text>
        <If when={!reached.loading()} else={<Spinner label={tr('Loading…')} />}>
          <If
            when={reached()}
            else={
              <Text
                role="alert"
                class="text-destructive"
                style={{fontSize: type.caption}}
              >
                {offline}
              </Text>
            }
          >
            <Each of={s().devices}>
              {d => (
                <View
                  class="bg-low border border-border rounded-(--radius)"
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.sm,
                    padding: space.sm,
                  }}
                >
                  <View style={{flex: 1}}>
                    <Text
                      class="text-foreground"
                      style={{fontSize: type.body, fontWeight: '600'}}
                    >
                      {d().here
                        ? `${d().label} · ${tr('This device')}`
                        : d().label}
                    </Text>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption}}
                    >
                      {tr('Last seen {0}', d().seen)}
                    </Text>
                  </View>
                  <If when={!d().here}>
                    <Button
                      label={tr('Remove')}
                      variant="ghost"
                      size="sm"
                      disabled={busy()}
                      onPress={() => void remove(d().id)}
                    />
                  </If>
                </View>
              )}
            </Each>
          </If>
        </If>
        <If when={error()}>
          <Text
            role="alert"
            class="text-destructive"
            style={{fontSize: type.caption}}
          >
            {error()}
          </Text>
        </If>
        <If when={!pending()}>
          <Text
            class="text-muted-foreground select-text"
            style={{fontSize: type.caption}}
          >
            {tr('Code ID: {0}', s().codeId)}
          </Text>
        </If>
        <Button
          label={tr('Activation and privacy')}
          variant="ghost"
          size="sm"
          onPress={() => askLearning({name: 'privacy'})}
        />
      </View>
    </Modal>
  );
}

/** The dialogs of the learning pages, one at a time; the app holds one. */
export function LearningDialogHost() {
  return (
    <If when={learningDialog()}>
      {dialog => {
        const d = dialog();
        return d.name === 'locked' ? (
          <LockedDialog title={d.title} lead={d.lead} />
        ) : d.name === 'claim' ? (
          <ClaimDialog />
        ) : d.name === 'confirm' ? (
          <ConfirmDialog
            source={d.source}
            order={d.order}
            consent={d.consent}
          />
        ) : d.name === 'devices' ? (
          <DevicesDialog code={d.code} />
        ) : d.name === 'orders' ? (
          <OrdersDialog />
        ) : d.name === 'privacy' ? (
          <NoticeDialog
            title={tr('Activation and privacy')}
            text={zh() ? PRIVACY_ZH : PRIVACY_EN}
            width={608}
          />
        ) : d.name === 'sources' ? (
          <NoticeDialog
            title={tr('Data sources and licenses')}
            text={DATA_NOTICE}
            width={588}
          />
        ) : d.name === 'known' ? (
          <KnownImportDialog />
        ) : (
          <LicenseDialog open onClose={() => askLearning()} />
        );
      }}
    </If>
  );
}

/** What the learning page keeps below its videos for the pack's seller:
 * the pitch before buying, the status card after. */
export function PackCard(props: {width: number}) {
  return (
    <If when={learningState().licensed} else={<Pitch width={props.width} />}>
      <StatusCard />
    </If>
  );
}
