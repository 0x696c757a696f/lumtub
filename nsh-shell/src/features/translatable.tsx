// Text with a Translation button under it (Flutter's Translatable): a press
// translates it into the chosen language and shows the translation as the
// layout and style say; immersive translation does so by itself for text
// in none of the languages the person reads. Nothing is sent before that.
import {
  cleanup,
  effect,
  type JSX,
  type Signal,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {Church, Translate} from 'lumtub-native';
import {tr, trMessage} from '../app/l10n';
import {
  bilingualTranslation,
  chineseAsOne,
  immersiveTranslation,
  neverTranslate,
  skipSameLanguage,
  translationConfig,
  translationFirst,
  translationStyle,
  useSwitch,
} from '../app/preferences';
import {
  immersiveTarget,
  languageLabel,
  standIn,
  translateForeign,
  translateTarget,
} from '../app/translation';
import {Button, space, TranslationView, translationText, type} from '../ui';

/** The languages immersive translation leaves alone. */
function readLanguages(): string[] {
  return [immersiveTarget(), ...neverTranslate()];
}

/** Whether immersive translation translates [text]. */
export function needsTranslation(text: string): boolean {
  return Translate.needs(text, readLanguages(), chineseAsOne());
}

export function Translatable(props: {
  text: string;
  /** Draws a text: the original or the translation, with [look] added to
   * its class (the translation's muted or underlined look). */
  render: (text: string, look: string) => JSX.Element;
  /** The Church's rite the text belongs to, as `Church` gives it, when
   * known; else the text's own words say. */
  rite?: () => string;
}) {
  const translation = signal<string | undefined>(undefined);
  const into = signal('');
  const showing = signal(false);
  const loading = signal(false);
  const error = signal('');
  const byImmersive = signal(false);
  let autoTried = false;
  let round = 0;

  const visible = () =>
    showing() && !(byImmersive() && !immersiveTranslation());

  async function toggle(quiet = false): Promise<void> {
    const target = quiet ? immersiveTarget() : translateTarget();
    if (untracked(visible)) {
      showing.set(false);
      byImmersive.set(false);
      return;
    }
    if (untracked(translation) !== undefined && untracked(into) === target) {
      showing.set(true);
      byImmersive.set(quiet);
      return;
    }
    const text = props.text;
    const asked = ++round;
    loading.set(true);
    error.set('');
    try {
      const kept = quiet ? [target, ...neverTranslate()] : [target];
      const done = await translateForeign(
        text,
        target,
        kept,
        quiet && chineseAsOne(),
        skipSameLanguage(),
        props.rite?.() || Church.rite(text),
      );
      if (asked !== round) return;
      loading.set(false);
      if (!done) {
        if (!quiet)
          error.set(
            tr('Already in {0}, nothing to translate', languageLabel(target)),
          );
        return;
      }
      translation.set(done);
      into.set(target);
      showing.set(true);
      byImmersive.set(quiet);
    } catch (e) {
      if (asked !== round) return;
      loading.set(false);
      if (!quiet)
        error.set(
          trMessage(e) ||
            tr('Translation failed. Check your network or proxy.'),
        );
    }
  }

  // A new service or language: what shows is made again the new way (the
  // cache answers what was made before). A new text, as a reused list cell
  // gets, was not asked for.
  const setup = () =>
    [
      props.text,
      translateTarget(),
      immersiveTarget(),
      chineseAsOne(),
      skipSameLanguage(),
      JSON.stringify(translationConfig()),
      ...neverTranslate(),
    ].join('|');
  let of = '';
  effect(() => {
    const now = setup();
    untracked(() => {
      const asked = props.text === of && showing() && !byImmersive();
      of = props.text;
      round++;
      translation.set(undefined);
      showing.set(false);
      byImmersive.set(false);
      loading.set(false);
      error.set('');
      autoTried = false;
      if (now && asked) void toggle();
    });
  });
  effect(() => {
    // Judged again after every change above.
    setup();
    if (!immersiveTranslation() || autoTried || !props.text.trim()) return;
    autoTried = true;
    if (untracked(() => needsTranslation(props.text)) && !untracked(visible))
      void toggle(true);
  });

  const shown = () => (visible() ? translation() : undefined);
  const beside = () => {
    const text = shown();
    return text !== undefined && bilingualTranslation() ? text : undefined;
  };
  const besideView = () => (
    <If when={beside()}>
      {text => (
        <View
          style={
            translationFirst()
              ? {paddingBottom: space.xs}
              : {paddingTop: space.xs}
          }
        >
          <TranslationView style={translationStyle()} label={tr('Translation')}>
            {props.render(text(), translationText(translationStyle()))}
          </TranslationView>
        </View>
      )}
    </If>
  );
  return (
    <View style={{alignItems: 'stretch'}}>
      <If when={translationFirst()}>{besideView()}</If>
      {props.render(
        shown() !== undefined && !bilingualTranslation()
          ? shown()!
          : props.text,
        '',
      )}
      <If when={!translationFirst()}>{besideView()}</If>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          flexWrap: 'wrap',
          gap: space.sm,
        }}
      >
        <Button
          label={
            visible()
              ? bilingualTranslation()
                ? tr('Hide translation')
                : tr('Show original')
              : tr('Translation')
          }
          icon="translate"
          variant="ghost"
          size="inline"
          busy={loading()}
          disabled={loading()}
          onPress={() => void toggle()}
        />
        <If when={error()}>
          <Text class="text-destructive" style={{fontSize: type.caption}}>
            {error()}
          </Text>
        </If>
      </View>
    </View>
  );
}

/** The immersive translation switch beside comments, posts and the chat. */
export function ImmersiveSwitch() {
  const notice = () => (immersiveTranslation() ? standIn() : '');
  return (
    <Button
      label={tr('Immersive translation')}
      hint={
        notice() ||
        tr(
          'Show translations in other languages automatically, as Translation layout says',
        )
      }
      icon={notice() ? 'warningCircle' : 'translate'}
      variant={immersiveTranslation() ? 'chosen' : 'chip'}
      iconSize={16}
      size="sm"
      active={immersiveTranslation()}
      onPress={() => useSwitch(immersiveTranslation, !immersiveTranslation())}
    />
  );
}

/** Chat messages asked to be translated by hand, by id. */
const chatAsked = new Map<string, Signal<boolean>>();
/** Chat translations made, by how they were asked, the setup and the id;
 * empty when the message needs none. */
const chatMade = new Map<string, Promise<string>>();
const CHAT_KEPT = 2000;

/** Whether chat message [id] was asked to be translated by hand. */
export function chatMessageAsked(id: string): Signal<boolean> {
  let asked = chatAsked.get(id);
  if (!asked) {
    asked = signal(false);
    chatAsked.set(id, asked);
    if (chatAsked.size > CHAT_KEPT)
      chatAsked.delete(chatAsked.keys().next().value!);
  }
  return asked;
}

/** A chat message's text with its translation while immersive translation
 * is on or it was asked for by hand, as the translation layout says; each
 * message is translated once, when it is first shown. */
export function ChatTranslation(props: {
  id: string;
  text: string;
  render: (text: string, look: string) => JSX.Element;
}) {
  const made = signal('');
  effect(() => {
    // What shows was made for the message or the setup before, and an
    // answer still on its way is for that one too.
    made.set('');
    let current = true;
    cleanup(() => (current = false));
    const asked = chatMessageAsked(props.id)();
    if (!asked && !immersiveTranslation()) return;
    const target = asked ? translateTarget() : immersiveTarget();
    const kept = asked ? [target] : readLanguages();
    const one = !asked && chineseAsOne();
    // Channel emoji are written as :name: and are no words to translate.
    const text = props.text.replace(/:[A-Za-z][\w-]*:/g, ' ').trim();
    const rite = Church.playing() || Church.rite(text);
    const key = [
      rite,
      asked,
      target,
      one,
      JSON.stringify(translationConfig()),
      ...kept,
      props.id,
    ].join('|');
    let job = chatMade.get(key);
    if (!job) {
      job = translateForeign(text, target, kept, one, true, rite).catch(
        () => '',
      );
      chatMade.set(key, job);
      if (chatMade.size > CHAT_KEPT)
        chatMade.delete(chatMade.keys().next().value!);
    }
    void job.then(done => current && made.set(done));
  });
  const original = () => props.render(props.text, '');
  const translated = () => (
    <TranslationView style={translationStyle()} label={tr('Translation')}>
      {props.render(made(), translationText(translationStyle()))}
    </TranslationView>
  );
  return (
    <If when={made()} else={original()}>
      <If when={bilingualTranslation()} else={props.render(made(), '')}>
        <View style={{gap: space.xs, alignItems: 'stretch'}}>
          <If when={translationFirst()}>{translated()}</If>
          {original()}
          <If when={!translationFirst()}>{translated()}</If>
        </View>
      </If>
    </If>
  );
}
