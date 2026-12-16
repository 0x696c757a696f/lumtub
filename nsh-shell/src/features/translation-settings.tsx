import {type JSX, List, signal, Text, View} from 'nsh';
import {Button as BaseButton, Input} from 'nsh/base';
import {Translate} from 'lumtub-native';
import {language, tr} from '../app/l10n';
import {
  bilingualTranslation,
  chineseAsOne,
  immersiveLanguage,
  immersiveTranslation,
  neverTranslate,
  skipSameLanguage,
  subtitlesByService,
  TITLE_TRANSLATIONS,
  titleTranslation,
  translateLanguage,
  translationConfig,
  translationFirst,
  TRANSLATION_STYLES,
  translationStyle,
  useChoice,
  useSwitch,
  useTranslationChoice,
  useTranslationConfig,
} from '../app/preferences';
import {
  languageLabel,
  languageLabels,
  translateTarget,
  TRANSLATION_LANGUAGES,
} from '../app/translation';
import {
  Button,
  Icon,
  type IconName,
  Modal,
  Picker,
  space,
  Tick,
  TranslationView,
  translationText,
  type,
} from '../ui';
import {type Entry, SettingRow, SwitchRow} from './settings';

const SERVICES = Translate.services();
const AI_PRESETS = Translate.aiPresets();
const PROMPTS = Translate.promptPresets();
const TONES = Translate.tones();
const SPEECH_PRESETS = Translate.speechPresets();
/** Changes each time a key is saved, for the rows naming them. */
const keysSaved = signal(0);

/** A text setting of the config, as a string. */
const text = (key: string) => String(translationConfig()[key] ?? '');
const service = () => text('service') || 'google';
const serviceRow = () => SERVICES.find(s => s.id === service()) ?? SERVICES[0];
const aiPreset = () =>
  AI_PRESETS.find(p => p.id === text('aiPreset')) ?? AI_PRESETS[0];
const aiBaseUrl = () => text('aiBaseUrl') || aiPreset().baseUrl;
const aiModel = () => text('aiModel') || aiPreset().model;
const speechPreset = () =>
  SPEECH_PRESETS.find(p => p.id === text('speechPreset')) ?? SPEECH_PRESETS[0];
const speechBaseUrl = () =>
  text('speechBaseUrl').trim() || speechPreset().baseUrl;
const speechModel = () => text('speechModel').trim() || speechPreset().model;

/** 设置 › 翻译与 AI (lib/ui/pages/translation_settings_page.dart): the
 * service behind translation and translated subtitles, the one AI
 * interface AI translation and AI summary share, and how translations
 * show. */
export function translationEntries(): Entry[] {
  const words = tr('Translation & AI');
  const entry = (title: string, row: () => JSX.Element): Entry => ({
    title,
    words,
    row,
  });
  const languageItems = () => {
    const names = languageLabels();
    return TRANSLATION_LANGUAGES.map((l, i) => ({
      value: l.code,
      title: names[i],
    }));
  };
  const rows: Entry[] = [
    entry(tr('Translation service'), () => (
      <SettingRow
        icon="translate"
        title={tr('Translation service')}
        subtitle={[
          tr(serviceRow().label),
          serviceRow().kind ? tr(serviceRow().kind) : '',
        ]
          .filter(Boolean)
          .join('\n')}
      >
        <Picker
          label={tr('Translation service')}
          searchLabel={tr('Search')}
          icon="translate"
          items={SERVICES.map(s => ({value: s.id, title: tr(s.label)}))}
          value={service()}
          onChange={v => useTranslationConfig({service: v})}
        />
      </SettingRow>
    )),
    entry(tr('Translation target language'), () => (
      <SettingRow
        icon="translate"
        title={tr('Translation target language')}
        subtitle={
          translateLanguage()
            ? languageLabel(translateLanguage())
            : tr(
                'Interface language ({0})',
                languageLabel(Translate.ofTag(language())),
              )
        }
      >
        <Picker
          label={tr('Translation target language')}
          searchLabel={tr('Search')}
          icon="translate"
          items={[
            {
              value: '',
              title: tr(
                'Interface language ({0})',
                languageLabel(Translate.ofTag(language())),
              ),
            },
            ...languageItems(),
          ]}
          value={translateLanguage()}
          onChange={v => useTranslationChoice({target: v})}
        />
      </SettingRow>
    )),
    entry(tr('Translate subtitles with this service too'), () => (
      <SwitchRow
        icon="subtitles"
        title={tr('Translate subtitles with this service too')}
        subtitle={
          serviceRow().subtitlesOnGoogle
            ? tr(
                "Available once another service is chosen; YouTube's own auto-translate is used by default",
              )
            : tr(
                "When off, YouTube's own auto-translate is used, and this service only when YouTube refuses",
              )
        }
        checked={subtitlesByService() && !serviceRow().subtitlesOnGoogle}
        disabled={serviceRow().subtitlesOnGoogle}
        onChange={on => useSwitch(subtitlesByService, on)}
      />
    )),
    entry(tr('API key'), () => <ServiceRows />),
    entry(tr('Test translation'), () => <TestButton ai={false} />),
    entry(tr('AI interface'), () => (
      <Note
        text={tr(
          'AI translation and AI summary share this one interface (OpenAI-compatible /chat/completions). Text is sent only when you use AI translation or click AI summary.',
        )}
      />
    )),
    entry(tr('Provider'), () => (
      <SettingRow
        icon="graph"
        title={tr('Provider')}
        subtitle={tr(aiPreset().label)}
      >
        <Picker
          label={tr('Provider')}
          searchLabel={tr('Search')}
          icon="graph"
          items={AI_PRESETS.map(p => ({value: p.id, title: tr(p.label)}))}
          value={aiPreset().id}
          onChange={v =>
            useTranslationConfig({aiPreset: v, aiBaseUrl: '', aiModel: ''})
          }
        />
      </SettingRow>
    )),
    entry(tr('Endpoint'), () => (
      <TextRow
        icon="link"
        title={tr('Endpoint')}
        value={text('aiBaseUrl')}
        shown={aiBaseUrl() || tr('Not set')}
        hint={
          aiPreset().baseUrl ||
          tr('OpenAI-compatible endpoint, such as https://example.com/v1')
        }
        onSave={v => useTranslationConfig({aiBaseUrl: v})}
      />
    )),
    entry(tr('Model'), () => <ModelRow />),
    entry(tr('API key'), () => (
      <KeyRow
        name="ai"
        label={tr(aiPreset().label)}
        optional={aiPreset().id === 'ollama' || aiPreset().id === 'custom'}
      />
    )),
    entry(tr('Test AI interface'), () => <TestButton ai />),
    entry(tr('AI translation'), () => <AiTranslationRows />),
    entry(tr('Speech recognition'), () => (
      <Note
        text={tr(
          'When a video has no subtitles, its audio can be sent to a speech recognition service to make timed subtitles for playback and AI summary. The audio is uploaded only when you click “Make subtitles with speech recognition”; the result is kept on this computer and not uploaded again.',
        )}
      />
    )),
    entry(tr('Speech recognition service'), () => (
      <SettingRow
        icon="waveform"
        title={tr('Speech recognition service')}
        subtitle={tr(speechPreset().label)}
      >
        <Picker
          label={tr('Speech recognition service')}
          searchLabel={tr('Search')}
          icon="waveform"
          items={SPEECH_PRESETS.map(p => ({value: p.id, title: tr(p.label)}))}
          value={speechPreset().id}
          onChange={v =>
            useTranslationConfig({
              speechPreset: v,
              speechBaseUrl: '',
              speechModel: '',
            })
          }
        />
      </SettingRow>
    )),
    entry(tr('Speech recognition'), () => <SpeechRows />),
    entry(tr('Immersive translation'), () => (
      <SettingRow
        icon="translate"
        title={tr('Immersive translation')}
        subtitle={tr(
          'When on, comments, posts and live chat in other languages are translated as you set under Translation layout; text already in the target language, or in one listed under Languages never translated, is left alone.',
        )}
      >
        <Picker
          label={tr('Immersive translation')}
          searchLabel={tr('Search')}
          icon="translate"
          items={[
            {value: 'off', title: tr('Close')},
            {
              value: '',
              title: tr(
                'Into the translation target language ({0})',
                languageLabel(translateTarget()),
              ),
            },
            ...languageItems().map(l => ({
              value: l.value,
              title: tr('Into {0}', l.title),
            })),
          ]}
          value={immersiveTranslation() ? immersiveLanguage() : 'off'}
          onChange={v => useTranslationChoice({immersive: v})}
        />
      </SettingRow>
    )),
    entry(tr('Translate titles in lists'), () => (
      <SettingRow
        icon="listNumbers"
        title={tr('Translate titles in lists')}
        subtitle={tr(
          'Video and playlist titles on Home, Explore, Subscriptions, History, search, channel and playlist pages are translated into the same language as immersive translation. Only titles that stay on screen for a moment are sent, and only the title text; titles already in that language, or in one never translated, are left alone. Translations are kept on this computer.',
        )}
      >
        <Picker
          label={tr('Translate titles in lists')}
          searchLabel={tr('Search')}
          icon="listNumbers"
          items={TITLE_TRANSLATIONS.map(t => ({
            value: t.id,
            title: tr(t.name),
          }))}
          value={titleTranslation()}
          onChange={v => useChoice(titleTranslation, TITLE_TRANSLATIONS, v)}
        />
      </SettingRow>
    )),
    entry(tr('Languages never translated'), () => <NeverTranslateRow />),
    entry(tr('Translation layout'), () => {
      const layout = () =>
        !bilingualTranslation()
          ? 'replace'
          : translationFirst()
            ? 'above'
            : 'below';
      return (
        <SettingRow icon="columns" title={tr('Translation layout')}>
          <Picker
            label={tr('Translation layout')}
            searchLabel={tr('Search')}
            icon="columns"
            items={[
              {value: 'below', title: tr('Original above, translation below')},
              {value: 'above', title: tr('Translation above, original below')},
              {
                value: 'replace',
                title: tr('Translation replaces the original'),
              },
            ]}
            value={layout()}
            onChange={v => (
              useSwitch(bilingualTranslation, v !== 'replace'),
              useSwitch(translationFirst, v === 'above')
            )}
          />
        </SettingRow>
      );
    }),
    entry(tr('Translation look'), () => (
      <SettingRow
        icon="paintRoller"
        title={tr('Translation look')}
        disabled={!bilingualTranslation()}
      >
        <Picker
          label={tr('Translation look')}
          searchLabel={tr('Search')}
          icon="paintRoller"
          disabled={!bilingualTranslation()}
          items={TRANSLATION_STYLES.map(t => ({
            value: t.id,
            title: tr(t.name),
          }))}
          value={translationStyle()}
          onChange={v => useChoice(translationStyle, TRANSLATION_STYLES, v)}
        />
      </SettingRow>
    )),
    entry(tr('Skip text already in the target language'), () => (
      <SwitchRow
        icon="skipForward"
        title={tr('Skip text already in the target language')}
        subtitle={tr(
          'Judged from the script, reliable for Chinese, Japanese, Korean, Russian and the like; Latin-script languages are told apart by their words once a line is long enough',
        )}
        checked={skipSameLanguage()}
        onChange={on => useSwitch(skipSameLanguage, on)}
      />
    )),
    entry(tr('Take Simplified and Traditional Chinese as one language'), () => (
      <SwitchRow
        icon="translate"
        title={tr('Take Simplified and Traditional Chinese as one language')}
        subtitle={tr(
          'Chinese in either script is left untranslated when the target is the other',
        )}
        checked={chineseAsOne()}
        onChange={on => useSwitch(chineseAsOne, on)}
      />
    )),
    entry(tr('Translation look'), () => <StylePreview />),
    entry(tr('Translation & AI'), () => (
      <Note
        text={
          service() === 'google'
            ? tr(
                'Text is sent only when you tap Translate or use translated subtitles; no account needed. Translations are cached on this computer for 7 days and removed when you clear the cache.',
              )
            : tr(
                'Text goes to the chosen service only when you tap Translate or use translated subtitles. Keys are encrypted with Windows on this computer and kept out of the settings file. Translations are cached on this computer for 7 days and removed when you clear the cache.',
              )
        }
      />
    )),
  ];
  return rows;
}

/** The chosen service's own settings: its key, server, region or APP ID. */
function ServiceRows() {
  const server = (key: string, hint: string) => (
    <TextRow
      icon="hardDrives"
      title={tr('Server address')}
      value={text(key)}
      shown={text(key) || tr('Not set')}
      hint={hint}
      onSave={v => useTranslationConfig({[key]: v})}
    />
  );
  return (
    <View>
      <If when={service() === 'microsoft'}>
        <KeyRow name="microsoft" label={tr(serviceRow().label)} optional />
        <If when={(keysSaved(), Translate.maskedKey('microsoft'))}>
          <TextRow
            icon="globe"
            title={tr('Azure region')}
            value={text('microsoftRegion')}
            shown={text('microsoftRegion') || tr('Global (not set)')}
            hint={tr('Region of the Azure resource, such as eastasia')}
            onSave={v => useTranslationConfig({microsoftRegion: v})}
          />
        </If>
        <Note
          text={tr(
            'Without a key it uses the free endpoint Microsoft Edge translates pages with; with an Azure key it uses the official API.',
          )}
        />
      </If>
      <If when={service() === 'deeplx'}>
        {server('deeplxServer', tr('e.g. http://localhost:1188/translate'))}
        <KeyRow name="deeplx" label="DeepLX" optional />
        <Note
          text={tr(
            "DeepLX is an open-source bridge to DeepL's web translator that you can host yourself; use only servers you trust.",
          )}
        />
      </If>
      <If when={service() === 'baidu'}>
        <TextRow
          icon="identificationBadge"
          title="APP ID"
          value={text('baiduAppId')}
          shown={text('baiduAppId') || tr('Not set')}
          hint={tr('APP ID from the Baidu Translate open platform')}
          onSave={v => useTranslationConfig({baiduAppId: v})}
        />
        <KeyRow name="baidu" label={tr(serviceRow().label)} />
      </If>
      <If when={service() === 'deepl'}>
        <KeyRow name="deepl" label="DeepL" />
        <Note
          text={tr(
            'Free keys end in :fx and use the free endpoint automatically.',
          )}
        />
      </If>
      <If when={service() === 'mymemory'}>
        <KeyRow
          name="mymemory"
          label="MyMemory"
          title={tr('Email (optional)')}
          hint={tr('Raises the daily allowance; sent only to MyMemory')}
          plain
        />
      </If>
      <If when={service() === 'libre'}>
        {server('libreServer', tr('For example https://libretranslate.com'))}
        <KeyRow name="libre" label="LibreTranslate" optional />
      </If>
    </View>
  );
}

/** 语音识别's endpoint, model and key, and the tips of its service. */
function SpeechRows() {
  const preset = speechPreset;
  return (
    <View>
      <TextRow
        icon="link"
        title={tr('Endpoint')}
        value={text('speechBaseUrl')}
        shown={speechBaseUrl() || tr('Not set')}
        hint={
          preset().baseUrl ||
          tr('OpenAI-compatible interface, such as http://localhost:8000/v1')
        }
        onSave={v => useTranslationConfig({speechBaseUrl: v})}
      />
      <TextRow
        icon="cpu"
        title={tr('Model')}
        value={text('speechModel')}
        shown={
          speechModel() ||
          (preset().modelOptional ? tr('Chosen by the service') : tr('Not set'))
        }
        hint={preset().model}
        onSave={v => useTranslationConfig({speechModel: v})}
      />
      <KeyRow
        name="speech"
        label={tr(preset().label)}
        optional={preset().id === 'custom'}
        dialog={tr('Speech recognition API key')}
        shared={() => Translate.speechKeyShared()}
      />
      <If when={preset().id === 'groq'}>
        <Note
          text={tr(
            'Get a free Groq key at console.groq.com; its free tier covers a few hours of audio a day.',
          )}
        />
      </If>
      <If when={preset().id !== 'groq' && preset().keysAt}>
        <Note text={tr('Get a key at {0}.', preset().keysAt)} />
      </If>
      <If when={preset().kind === 'assemblyai'}>
        <Note
          text={tr(
            'Leave the model empty to use the service default, or name models separated by commas, such as universal-3-5-pro,universal-2.',
          )}
        />
      </If>
      <If when={preset().kind === 'gemini'}>
        <Note
          text={tr(
            'Gemini writes the times itself, so subtitles can be a second or two off; the other services time every word.',
          )}
        />
      </If>
      <If when={preset().kind === 'soniox' || preset().kind === 'assemblyai'}>
        <Note
          text={tr(
            'The audio is uploaded to the service, transcribed there and deleted from it once the subtitles are back.',
          )}
        />
      </If>
    </View>
  );
}

/** The AI translation's prompt, style, glossary, temperature and context. */
function AiTranslationRows() {
  const glossary = () => text('aiGlossary');
  const temperature = () => Number(translationConfig()['aiTemperature'] ?? 0.3);
  const context = () => Number(translationConfig()['aiContext'] ?? 0);
  return (
    <If
      when={service() === 'ai'}
      else={
        <Note
          text={tr(
            'To translate with AI, set “Translation service” above to “AI model”.',
          )}
        />
      }
    >
      <View>
        <SettingRow icon="notePencil" title={tr('Prompt')}>
          <Picker
            label={tr('Prompt')}
            searchLabel={tr('Search')}
            icon="notePencil"
            items={[
              ...PROMPTS.map(p => ({value: p.id, title: tr(p.label)})),
              {value: 'custom', title: tr('Custom')},
            ]}
            value={text('promptPreset')}
            onChange={v => useTranslationConfig({promptPreset: v})}
          />
        </SettingRow>
        <If when={text('promptPreset') === 'custom'}>
          <TextRow
            icon="notepad"
            title={tr('Custom prompt')}
            value={text('customPrompt') || PROMPTS[0].text}
            shown={
              text('customPrompt') ||
              tr('Not set, using “{0}”', tr(PROMPTS[0].label))
            }
            hint=""
            multiline
            onSave={v => useTranslationConfig({customPrompt: v})}
          />
        </If>
        <SettingRow icon="cards" title={tr('Translation style')}>
          <Picker
            label={tr('Translation style')}
            searchLabel={tr('Search')}
            icon="cards"
            items={TONES.map(t => ({value: t.id, title: tr(t.label)}))}
            value={(TONES.find(t => t.id === text('aiTone')) ?? TONES[0]).id}
            onChange={v => useTranslationConfig({aiTone: v})}
          />
        </SettingRow>
        <TextRow
          icon="bookOpen"
          title={tr('Glossary')}
          value={glossary()}
          shown={
            glossary().trim()
              ? tr(
                  '{0} entries',
                  glossary()
                    .split('\n')
                    .filter(l => l.includes('=')).length,
                )
              : tr('Not set')
          }
          hint={tr('One per line: original=translation, e.g. Lumtub=Lumtub')}
          multiline
          onSave={v => useTranslationConfig({aiGlossary: v})}
        />
        <SettingRow
          icon="thermometer"
          title={tr('Temperature')}
          subtitle={tr(
            '{0} (lower is steadier, higher is freer)',
            temperature().toFixed(1),
          )}
        >
          <Picker
            label={tr('Temperature')}
            searchLabel={tr('Search')}
            icon="thermometer"
            items={Array.from({length: 16}, (_, i) => ({
              value: (i / 10).toFixed(1),
              title: (i / 10).toFixed(1),
            }))}
            value={temperature().toFixed(1)}
            onChange={v => useTranslationConfig({aiTemperature: Number(v)})}
          />
        </SettingRow>
        <SettingRow
          icon="listNumbers"
          title={tr('Subtitle context')}
          subtitle={
            context() === 0
              ? tr('Close')
              : tr(
                  'Sends the previous {0} lines so names and tone stay consistent',
                  context(),
                )
          }
        >
          <Picker
            label={tr('Subtitle context')}
            searchLabel={tr('Search')}
            icon="listNumbers"
            items={Array.from({length: 11}, (_, i) => ({
              value: String(i),
              title: i === 0 ? tr('Close') : `${i}${tr(' lines')}`,
            }))}
            value={String(context())}
            onChange={v => useTranslationConfig({aiContext: Number(v)})}
          />
        </SettingRow>
        <Note
          text={tr(
            'Uses an OpenAI-compatible /chat/completions endpoint. In the prompt, {target} becomes the target language and {lines} the number of lines. Subtitles are translated line by line, and a reply with the wrong number of lines is retried once.',
          )}
        />
      </View>
    </If>
  );
}

/** A tip under the rows (`tip`). */
function Note(props: {text: string}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        gap: space.sm,
        paddingHorizontal: space.lg,
        paddingVertical: space.sm,
      }}
    >
      <Icon name="info" size={16} tone="muted-foreground" />
      <Text
        class="text-muted-foreground select-text"
        style={{fontSize: type.caption, flex: 1}}
      >
        {props.text}
      </Text>
    </View>
  );
}

const FIELD =
  'bg-card border border-input rounded-(--radius) text-foreground placeholder:text-muted-foreground focus:border-ring';

/** A text of the settings, typed in a dialog (`TextEditDialog`); one-line
 * values lose their spaces, as the Flutter app's do. */
function TextRow(props: {
  icon: IconName;
  title: string;
  value: string;
  shown: string;
  hint: string;
  multiline?: boolean;
  onSave: (value: string) => void;
}) {
  const open = signal(false);
  const typed = signal('');
  const save = () => {
    open.set(false);
    props.onSave(props.multiline ? typed().trim() : typed().replace(/\s/g, ''));
  };
  return (
    <>
      <SettingRow
        icon={props.icon}
        title={props.title}
        subtitle={props.shown}
        onPress={() => (typed.set(props.value), open.set(true))}
      />
      <Modal
        open={open()}
        title={props.title}
        width={props.multiline ? 560 : 420}
        onClose={() => open.set(false)}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => open.set(false)}
            />
            <Button label={tr('Save')} onPress={save} />
          </>
        }
      >
        <Input
          value={typed()}
          placeholder={props.hint}
          accessibilityLabel={props.title}
          multiline={props.multiline}
          autoFocus
          onChange={e => typed.set(e.value)}
          onSubmit={() => !props.multiline && save()}
          class={`${FIELD} ${props.multiline ? 'font-mono' : ''}`}
          style={{
            height: props.multiline ? 200 : 32,
            paddingHorizontal: space.sm,
            fontSize: type.body,
          }}
        />
      </Modal>
    </>
  );
}

/** A key kept encrypted on this computer (`keyItem`, `_KeyDialog`); with
 * [plain], a value shown as it is (MyMemory's email). */
function KeyRow(props: {
  name: string;
  label: string;
  optional?: boolean;
  title?: string;
  dialog?: string;
  hint?: string;
  plain?: boolean;
  shared?: () => boolean;
}) {
  const open = signal(false);
  const shownKey = signal(false);
  const typed = signal('');
  const masked = () => (
    keysSaved(),
    translationConfig(),
    Translate.maskedKey(props.name)
  );
  const shared = () => (
    keysSaved(),
    translationConfig(),
    props.shared?.() ?? false
  );
  const title = () =>
    props.title ?? (props.optional ? tr('API key (optional)') : tr('API key'));
  const save = (key: string) => {
    open.set(false);
    try {
      Translate.saveKey(props.name, key.trim());
    } catch {
      // Kept until Lumtub closes, as the Flutter app says.
    }
    keysSaved.set(keysSaved() + 1);
  };
  return (
    <>
      <SettingRow
        icon="key"
        title={title()}
        subtitle={
          masked()
            ? tr('Set ({0})', masked())
            : shared()
              ? tr('Uses the AI interface key')
              : tr('Not set')
        }
        onPress={() => (
          typed.set(''),
          shownKey.set(Boolean(props.plain)),
          open.set(true)
        )}
      />
      <Modal
        open={open()}
        title={
          props.dialog ?? props.title ?? tr('API key for {0}', props.label)
        }
        onClose={() => open.set(false)}
        actions={
          <>
            <If when={masked()}>
              <Button
                label={tr('Delete key')}
                variant="ghost"
                onPress={() => save('')}
              />
            </If>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => open.set(false)}
            />
            <Button label={tr('Save')} onPress={() => save(typed())} />
          </>
        }
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Input
            value={typed()}
            placeholder={props.hint ?? tr('Paste the key')}
            accessibilityLabel={title()}
            masked={!shownKey()}
            autoCorrect={false}
            autoFocus
            onChange={e => typed.set(e.value)}
            onSubmit={() => save(typed())}
            class={FIELD}
            style={{
              flex: 1,
              height: 32,
              paddingHorizontal: space.sm,
              fontSize: type.body,
            }}
          />
          <If when={!props.plain}>
            <Button
              label={shownKey() ? tr('Hide') : tr('Show')}
              icon={shownKey() ? 'eyeSlash' : 'eye'}
              iconOnly
              variant="ghost"
              onPress={() => shownKey.set(!shownKey())}
            />
          </If>
        </View>
      </Modal>
    </>
  );
}

/** Checks the service, or the AI interface, with a short sentence
 * (`_TestButton`). */
function TestButton(props: {ai: boolean}) {
  const testing = signal(false);
  const result = signal<{text: string; failed: boolean} | null>(null);
  const test = async () => {
    testing.set(true);
    result.set(null);
    try {
      const text = props.ai
        ? (
            await Translate.complete(
              'Answer in one short sentence.',
              'Say hello and name the model you are.',
              0.3,
            )
          )
            .replace(/<think>[\s\S]*?<\/think>/g, '')
            .trim()
        : await Translate.translate(
            'Subtitles and comments can be translated here.',
            translateTarget(),
            '',
          );
      result.set({text, failed: false});
    } catch (error) {
      result.set({text: String(error), failed: true});
    } finally {
      testing.set(false);
    }
  };
  return (
    <View
      style={{
        paddingHorizontal: space.lg,
        paddingVertical: space.sm,
        gap: space.sm,
        alignItems: 'flex-start',
      }}
    >
      <Button
        label={props.ai ? tr('Test AI interface') : tr('Test translation')}
        icon="playFill"
        variant="secondary"
        busy={testing()}
        disabled={testing()}
        onPress={() => void test()}
      />
      <If when={result()}>
        {r => (
          <Text
            class={`${r().failed ? 'text-destructive' : 'text-foreground'} select-text`}
            style={{fontSize: type.body}}
          >
            {r().text}
          </Text>
        )}
      </If>
    </View>
  );
}

/** The model: the endpoint's own list to pick from, or a name typed in
 * when it lists none or can't be reached (`_pickModel`). */
function ModelRow() {
  const models = signal<string[] | null>(null);
  const typing = signal(false);
  const said = signal('');
  const look = async () => {
    said.set('');
    try {
      const list = await Translate.listModels('', '');
      if (list.length === 0) typing.set(true);
      else models.set(list);
    } catch {
      typing.set(true);
    }
  };
  return (
    <>
      <SettingRow
        icon="cpu"
        title={tr('Model')}
        subtitle={said() || aiModel() || tr('Not set')}
        onPress={() => void look()}
      >
        <Button
          label={tr('Model name')}
          icon="pencilSimple"
          iconOnly
          variant="ghost"
          onPress={() => typing.set(true)}
        />
      </SettingRow>
      <Modal
        open={models() !== null}
        title={tr('Model')}
        width={480}
        onClose={() => models.set(null)}
        actions={
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => models.set(null)}
          />
        }
      >
        <View style={{maxHeight: 360}}>
          <Each of={[...(models() ?? []), '\u0000type']} key={(m: string) => m}>
            {m => (
              <BaseButton
                accessibilityLabel={
                  m() === '\u0000type' ? `${tr('Model name')}…` : m()
                }
                selected={m() === aiModel()}
                onPress={() => {
                  models.set(null);
                  if (m() === '\u0000type') typing.set(true);
                  else useTranslationConfig({aiModel: m()});
                }}
                class="rounded-(--radius) hover:bg-accent aria-selected:bg-selected"
                style={{paddingHorizontal: space.sm, paddingVertical: space.xs}}
              >
                <Text
                  class="text-popover-foreground"
                  style={{fontSize: type.body}}
                >
                  {m() === '\u0000type' ? `${tr('Model name')}…` : m()}
                </Text>
              </BaseButton>
            )}
          </Each>
        </View>
      </Modal>
      <If when={typing()}>
        <ModelTyping onDone={() => typing.set(false)} />
      </If>
    </>
  );
}

/** Types a model's name. */
function ModelTyping(props: {onDone: () => void}) {
  const typed = signal(text('aiModel'));
  const save = () => {
    props.onDone();
    useTranslationConfig({aiModel: typed().trim()});
  };
  return (
    <Modal
      open
      title={tr('Model')}
      onClose={props.onDone}
      actions={
        <>
          <Button label={tr('Cancel')} variant="ghost" onPress={props.onDone} />
          <Button label={tr('Save')} onPress={save} />
        </>
      }
    >
      <Input
        value={typed()}
        placeholder={aiPreset().model || tr('Model name')}
        accessibilityLabel={tr('Model')}
        autoFocus
        onChange={e => typed.set(e.value)}
        onSubmit={save}
        class={FIELD}
        style={{height: 32, paddingHorizontal: space.sm, fontSize: type.body}}
      />
    </Modal>
  );
}

/** The languages the user reads, which translation leaves alone
 * (`_NeverTranslateDialog`). */
function NeverTranslateRow() {
  const open = signal(false);
  const chosen = signal<string[]>([]);
  return (
    <>
      <SettingRow
        icon="skipForward"
        title={tr('Languages never translated')}
        subtitle={
          neverTranslate().length === 0
            ? tr('None besides the target language')
            : neverTranslate().map(languageLabel).join(', ')
        }
        onPress={() => (chosen.set(neverTranslate()), open.set(true))}
      />
      <Modal
        open={open()}
        title={tr('Languages never translated')}
        onClose={() => open.set(false)}
        actions={
          <>
            <Button
              label={tr('Cancel')}
              variant="ghost"
              onPress={() => open.set(false)}
            />
            <Button
              label={tr('Save')}
              onPress={() => (
                open.set(false),
                useTranslationChoice({never: chosen()})
              )}
            />
          </>
        }
      >
        <View style={{height: 360}}>
          <List
            each={TRANSLATION_LANGUAGES.map((l, i) => ({
              code: l.code,
              name: languageLabels()[i],
            }))}
            keyExtractor={l => l.code}
            style={{flex: 1}}
          >
            {l => (
              <Tick
                checked={chosen().includes(l().code)}
                label={l().name}
                onChange={on =>
                  chosen.set(
                    on
                      ? [...chosen(), l().code]
                      : chosen().filter(c => c !== l().code),
                  )
                }
              >
                <Text
                  class="text-popover-foreground"
                  style={{fontSize: type.body}}
                >
                  {l().name}
                </Text>
              </Tick>
            )}
          </List>
        </View>
      </Modal>
    </>
  );
}

/** The original and its translation, as Translation shows them. */
function StylePreview() {
  const sample = 'This video explains how the new engine works.';
  const line = (text: string, look: string) => (
    <Text class={look || 'text-foreground'} style={{fontSize: type.body}}>
      {text}
    </Text>
  );
  const translation = () => (
    <TranslationView style={translationStyle()} label={tr('Translation')}>
      {line(tr(sample), translationText(translationStyle()))}
    </TranslationView>
  );
  return (
    <View
      class="bg-muted rounded-(--radius-lg)"
      style={{
        padding: space.md,
        gap: space.xs,
        marginHorizontal: space.lg,
        marginTop: space.sm,
      }}
    >
      <If when={bilingualTranslation()} else={line(tr(sample), '')}>
        <If when={translationFirst()}>{translation()}</If>
        {line(sample, '')}
        <If when={!translationFirst()}>{translation()}</If>
      </If>
    </View>
  );
}
