import {computed, type JSX, List, signal, Text, View} from 'nsh';
import {Summary, Translate} from 'lumtub-native';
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
import {say} from '../app/say';
import {
  answered,
  languageLabel,
  languageLabels,
  standIn,
  translateTarget,
  TRANSLATION_LANGUAGES,
} from '../app/translation';
import {
  smoothWheel,
  Button,
  dismiss,
  type IconName,
  Modal,
  Prompt,
  space,
  TextInput,
  Tick,
  translationText,
  TranslationView,
  type,
} from '../ui';
import {type Entry, headerEntry, tipEntry} from './setting-section';
import {SelectDialog, SettingRow, SwitchRow} from './setting-tiles';

const SERVICES = Translate.services();
const AI_PRESETS = Translate.aiPresets();
const PROMPTS = Translate.promptPresets();
const TONES = Translate.tones();
const SPEECH_PRESETS = Translate.speechPresets();
/** Changes each time a key is saved, for the rows naming them. */
const keysSaved = signal(0);

/** A text setting of the config, as a string. */
const text = (key: string) => String(translationConfig()[key] ?? '');
const service = computed(() => text('service') || 'google');
const serviceRow = () => SERVICES.find(s => s.id === service()) ?? SERVICES[0];
/** The chosen translation service's name. */
export const translationServiceName = () => tr(serviceRow().label);
const aiPreset = computed(
  () => AI_PRESETS.find(p => p.id === text('aiPreset')) ?? AI_PRESETS[0],
);
const aiBaseUrl = () => text('aiBaseUrl') || aiPreset().baseUrl;
const aiModel = () => text('aiModel') || aiPreset().model;
const speechPreset = computed(
  () =>
    SPEECH_PRESETS.find(p => p.id === text('speechPreset')) ??
    SPEECH_PRESETS[0],
);
const ownPrompt = computed(() => text('promptPreset') === 'custom');
const speechBaseUrl = () =>
  text('speechBaseUrl').trim() || speechPreset().baseUrl;
const speechModel = () => text('speechModel').trim() || speechPreset().model;

/** Settings › Translation and AI (lib/ui/pages/translation_settings_page.dart): the
 * service behind translation and translated subtitles, the one AI
 * interface AI translation and AI summary share, and how translations
 * show. */
/** What the row that opens "Translation & AI" says now. */
export function translationSummary(): string {
  return tr(
    'Translation: {0} · AI: {1}',
    tr(serviceRow().label),
    Summary.can() ? aiModel() : tr('Not set'),
  );
}

export function translationEntries(): Entry[] {
  const languageItems = () => {
    const names = languageLabels();
    return TRANSLATION_LANGUAGES.map((l, i) => ({
      value: l.code,
      title: names[i],
    }));
  };
  return [
    entry(tr('Translation service'), () => (
      <SettingRow
        icon="translate"
        title={tr('Translation service')}
        pick={{
          items: SERVICES.map(s => ({value: s.id, title: tr(s.label)})),
          value: service(),
          onChange: v => useTranslationConfig({service: v}),
        }}
      />
    )),
    ...(serviceRow().kind ? [tipEntry(() => tr(serviceRow().kind))] : []),
    ...(standIn() ? [tipEntry(standIn)] : []),
    entry(tr('Translation target language'), () => (
      <SettingRow
        icon="translate"
        title={tr('Translation target language')}
        pick={{
          items: [
            {
              value: '',
              title: tr(
                'Interface language ({0})',
                languageLabel(Translate.ofTag(language())),
              ),
            },
            ...languageItems(),
          ],
          value: translateLanguage(),
          onChange: v => useTranslationChoice({target: v}),
        }}
      />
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
    ...serviceEntries(),
    entry(tr('Test translation'), () => <TestButton ai={false} />),
    headerEntry(tr('AI interface')),
    tipEntry(() =>
      tr(
        'AI translation and AI summary share this one interface (OpenAI-compatible /chat/completions). Text is sent only when you use AI translation or click AI summary.',
      ),
    ),
    entry(tr('Provider'), () => (
      <SettingRow
        icon="graph"
        title={tr('Provider')}
        pick={{
          items: AI_PRESETS.map(p => ({value: p.id, title: tr(p.label)})),
          value: aiPreset().id,
          onChange: v =>
            useTranslationConfig({aiPreset: v, aiBaseUrl: '', aiModel: ''}),
        }}
      />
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
    ...aiEntries(),
    headerEntry(tr('Speech recognition')),
    tipEntry(() =>
      tr(
        'When a video has no subtitles, its audio can be sent to a speech recognition service to make timed subtitles for playback and AI summary. The audio is uploaded only when you click “Make subtitles with speech recognition”; the result is kept on this computer and not uploaded again.',
      ),
    ),
    entry(tr('Speech recognition service'), () => (
      <SettingRow
        icon="waveform"
        title={tr('Speech recognition service')}
        pick={{
          items: SPEECH_PRESETS.map(p => ({value: p.id, title: tr(p.label)})),
          value: speechPreset().id,
          onChange: v =>
            useTranslationConfig({
              speechPreset: v,
              speechBaseUrl: '',
              speechModel: '',
            }),
        }}
      />
    )),
    ...speechEntries(),
    headerEntry(tr('Show')),
    entry(tr('Immersive translation'), () => (
      <SettingRow
        icon="translate"
        title={tr('Immersive translation')}
        pick={{
          items: [
            {value: 'off', title: tr('Off')},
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
          ],
          value: immersiveTranslation() ? immersiveLanguage() : 'off',
          onChange: v => useTranslationChoice({immersive: v}),
        }}
      />
    )),
    tipEntry(() =>
      tr(
        'When on, comments, posts and live chat in other languages are translated as you set under Translation layout; text already in the target language, or in one listed under Languages never translated, is left alone.',
      ),
    ),
    entry(tr('Translate titles in lists'), () => (
      <SettingRow
        icon="listNumbers"
        title={tr('Translate titles in lists')}
        pick={{
          items: TITLE_TRANSLATIONS.map(t => ({
            value: t.id,
            title: tr(t.name),
          })),
          value: titleTranslation(),
          onChange: v => useChoice(titleTranslation, TITLE_TRANSLATIONS, v),
        }}
      />
    )),
    tipEntry(() =>
      tr(
        'Video and playlist titles on Home, Explore, Subscriptions, History, search, channel and playlist pages are translated into the same language as immersive translation. Only titles that stay on screen for a moment are sent, and only the title text; titles already in that language, or in one never translated, are left alone. Translations are kept on this computer.',
      ),
    ),
    entry(tr('Languages never translated'), () => <NeverTranslateRow />),
    entry(tr('Translation layout'), () => {
      const layout = () =>
        !bilingualTranslation()
          ? 'replace'
          : translationFirst()
            ? 'above'
            : 'below';
      return (
        <SettingRow
          icon="columns"
          title={tr('Translation layout')}
          pick={{
            items: [
              {value: 'below', title: tr('Original above, translation below')},
              {value: 'above', title: tr('Translation above, original below')},
              {
                value: 'replace',
                title: tr('Translation replaces the original'),
              },
            ],
            value: layout(),
            onChange: v => (
              useSwitch(bilingualTranslation, v !== 'replace'),
              useSwitch(translationFirst, v === 'above')
            ),
          }}
        />
      );
    }),
    entry(tr('Translation look'), () => (
      <SettingRow
        icon="paintRoller"
        title={tr('Translation look')}
        disabled={!bilingualTranslation()}
        pick={{
          items: TRANSLATION_STYLES.map(t => ({
            value: t.id,
            title: tr(t.name),
          })),
          value: translationStyle(),
          onChange: v => useChoice(translationStyle, TRANSLATION_STYLES, v),
        }}
      />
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
    tipEntry(() =>
      service() === 'google'
        ? tr(
            'Text is sent only when you tap Translate or use translated subtitles; no account needed. Translations are cached on this computer for 7 days and removed when you clear the cache.',
          )
        : tr(
            'Text goes to the chosen service only when you tap Translate or use translated subtitles. Keys are encrypted with Windows on this computer and kept out of the settings file. Translations are cached on this computer for 7 days and removed when you clear the cache.',
          ),
    ),
  ];
}

/** A row of this page, found by the page's name. */
const entry = (title: string, row: () => JSX.Element): Entry => ({
  title,
  words: tr('Translation & AI'),
  row,
});

/** The chosen service's own settings: its key, server, region or APP ID. */
function serviceEntries(): Entry[] {
  const server = (key: string, hint: string) =>
    entry(tr('Server address'), () => (
      <TextRow
        icon="hardDrives"
        title={tr('Server address')}
        value={text(key)}
        shown={text(key) || tr('Not set')}
        hint={hint}
        onSave={v => useTranslationConfig({[key]: v})}
      />
    ));
  const key = (optional?: boolean) =>
    entry(tr('API key'), () => (
      <KeyRow
        name={service()}
        label={tr(serviceRow().label)}
        optional={optional}
      />
    ));
  switch (service()) {
    case 'microsoft':
      return [
        headerEntry(tr('Microsoft Translator')),
        key(true),
        ...((keysSaved(), Translate.maskedKey('microsoft'))
          ? [
              entry(tr('Azure region'), () => (
                <TextRow
                  icon="globe"
                  title={tr('Azure region')}
                  value={text('microsoftRegion')}
                  shown={text('microsoftRegion') || tr('Global (not set)')}
                  hint={tr('Region of the Azure resource, such as eastasia')}
                  onSave={v => useTranslationConfig({microsoftRegion: v})}
                />
              )),
            ]
          : []),
        tipEntry(() =>
          tr(
            'Without a key it uses the free endpoint Microsoft Edge translates pages with; with an Azure key it uses the official API.',
          ),
        ),
      ];
    case 'deeplx':
      return [
        headerEntry('DeepLX'),
        server('deeplxServer', tr('e.g. http://localhost:1188/translate')),
        key(true),
        tipEntry(() =>
          tr(
            "DeepLX is an open-source bridge to DeepL's web translator that you can host yourself; use only servers you trust.",
          ),
        ),
      ];
    case 'baidu':
      return [
        headerEntry(tr('Baidu Translate')),
        entry('APP ID', () => (
          <TextRow
            icon="identificationBadge"
            title="APP ID"
            value={text('baiduAppId')}
            shown={text('baiduAppId') || tr('Not set')}
            hint={tr('APP ID from the Baidu Translate open platform')}
            onSave={v => useTranslationConfig({baiduAppId: v})}
          />
        )),
        key(),
      ];
    case 'deepl':
      return [
        headerEntry('DeepL'),
        key(),
        tipEntry(() =>
          tr('Free keys end in :fx and use the free endpoint automatically.'),
        ),
      ];
    case 'mymemory':
      return [
        headerEntry('MyMemory'),
        entry(tr('Email (optional)'), () => (
          <KeyRow
            name="mymemory"
            label="MyMemory"
            title={tr('Email (optional)')}
            hint={tr('Raises the daily allowance; sent only to MyMemory')}
            plain
          />
        )),
      ];
    case 'libre':
      return [
        headerEntry('LibreTranslate'),
        server('libreServer', tr('For example https://libretranslate.com')),
        key(true),
      ];
    default:
      return [];
  }
}

/** Speech recognition's endpoint, model and key, and the tips of its
 * service. */
function speechEntries(): Entry[] {
  const preset = speechPreset;
  const {id, kind, keysAt} = preset();
  return [
    entry(tr('Endpoint'), () => (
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
    )),
    entry(tr('Model'), () => (
      <TextRow
        icon="cpu"
        fill
        title={tr('Model')}
        value={text('speechModel')}
        shown={
          speechModel() ||
          (preset().modelOptional ? tr('Chosen by the service') : tr('Not set'))
        }
        hint={preset().model}
        onSave={v => useTranslationConfig({speechModel: v})}
      />
    )),
    entry(tr('API key'), () => (
      <KeyRow
        name="speech"
        label={tr(preset().label)}
        optional={preset().id === 'custom'}
        dialog={tr('Speech recognition API key')}
        shared={() => Translate.speechKeyShared()}
      />
    )),
    ...(id === 'groq'
      ? [
          tipEntry(() =>
            tr(
              'Get a free Groq key at console.groq.com; its free tier covers a few hours of audio a day.',
            ),
          ),
        ]
      : keysAt
        ? [tipEntry(() => tr('Get a key at {0}.', keysAt))]
        : []),
    ...(kind === 'assemblyai'
      ? [
          tipEntry(() =>
            tr(
              'Leave the model empty to use the service default, or name models separated by commas, such as universal-3-5-pro,universal-2.',
            ),
          ),
        ]
      : []),
    ...(kind === 'gemini'
      ? [
          tipEntry(() =>
            tr(
              'Gemini writes the times itself, so subtitles can be a second or two off; the other services time every word.',
            ),
          ),
        ]
      : []),
    ...(kind === 'soniox' || kind === 'assemblyai'
      ? [
          tipEntry(() =>
            tr(
              'The audio is uploaded to the service, transcribed there and deleted from it once the subtitles are back.',
            ),
          ),
        ]
      : []),
  ];
}

/** The AI translation's prompt, style, glossary, temperature and context. */
function aiEntries(): Entry[] {
  if (service() !== 'ai')
    return [
      tipEntry(() =>
        tr(
          'To translate with AI, set “Translation service” above to “AI model”.',
        ),
      ),
    ];
  const glossary = () => text('aiGlossary');
  const temperature = () => Number(translationConfig()['aiTemperature'] ?? 0.3);
  const context = () => Number(translationConfig()['aiContext'] ?? 0);
  return [
    headerEntry(tr('AI translation')),
    entry(tr('Prompt'), () => (
      <SettingRow
        icon="notePencil"
        title={tr('Prompt')}
        pick={{
          items: [
            ...PROMPTS.map(p => ({value: p.id, title: tr(p.label)})),
            {value: 'custom', title: tr('Custom')},
          ],
          value: text('promptPreset'),
          onChange: v => useTranslationConfig({promptPreset: v}),
        }}
      />
    )),
    ...(ownPrompt()
      ? [
          entry(tr('Custom prompt'), () => (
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
          )),
        ]
      : []),
    entry(tr('Translation style'), () => (
      <SettingRow
        icon="cards"
        title={tr('Translation style')}
        pick={{
          items: TONES.map(t => ({value: t.id, title: tr(t.label)})),
          value: (TONES.find(t => t.id === text('aiTone')) ?? TONES[0]).id,
          onChange: v => useTranslationConfig({aiTone: v}),
        }}
      />
    )),
    entry(tr('Glossary'), () => (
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
    )),
    entry(tr('Temperature'), () => (
      <SettingRow
        icon="thermometer"
        title={tr('Temperature')}
        subtitle={tr(
          '{0} (lower is steadier, higher is freer)',
          temperature().toFixed(1),
        )}
        slide={{
          value: temperature(),
          min: 0,
          max: 1.5,
          step: 0.1,
          digits: 1,
          onChange: v => useTranslationConfig({aiTemperature: v}),
        }}
      />
    )),
    entry(tr('Subtitle context'), () => (
      <SettingRow
        icon="listNumbers"
        title={tr('Subtitle context')}
        subtitle={
          context() === 0
            ? tr('Off')
            : tr(
                'Sends the previous {0} lines so names and tone stay consistent',
                context(),
              )
        }
        slide={{
          value: context(),
          min: 0,
          max: 10,
          step: 1,
          suffix: tr(' lines'),
          onChange: v => useTranslationConfig({aiContext: v}),
        }}
      />
    )),
    tipEntry(() =>
      tr(
        'Uses an OpenAI-compatible /chat/completions endpoint. In the prompt, {target} becomes the target language and {lines} the number of lines. Subtitles are translated line by line, and a reply with the wrong number of lines is retried once.',
      ),
    ),
  ];
}

/** A text of the settings, typed in a dialog (`TextEditDialog`); one-line
 * values lose their spaces, as the Flutter app's do. */
function TextRow(props: {
  icon: IconName;
  /** Its icon filled. */
  fill?: boolean;
  title: string;
  value: string;
  shown: string;
  hint: string;
  multiline?: boolean;
  onSave: (value: string) => void;
}) {
  const open = signal(false);
  return (
    <>
      <SettingRow
        icon={props.icon}
        fill={props.fill}
        title={props.title}
        subtitle={props.shown}
        onPress={() => open.set(true)}
      />
      <If when={open()}>
        <Prompt
          title={props.title}
          label={props.title}
          hint={props.hint}
          confirm={tr('Save')}
          initial={props.value}
          lines={props.multiline ? 8 : undefined}
          code={props.multiline}
          onDone={text => {
            open.set(false);
            if (text !== undefined)
              props.onSave(
                props.multiline ? text.trim() : text.replace(/\s/g, ''),
              );
          }}
        />
      </If>
    </>
  );
}

/** A key kept encrypted on this computer (`keyItem`, `_KeyDialog`); with
 * [plain], a value shown as it is (MyMemory's email). */
export function KeyRow(props: {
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
  // Nothing typed keeps the saved key; only "Delete key" removes it.
  const keep = () => (typed().trim() ? save(typed()) : open.set(false));
  return (
    <>
      <SettingRow
        icon="key"
        fill
        title={title()}
        subtitle={
          masked()
            ? tr('Set ({0})', masked())
            : shared()
              ? tr('Uses the AI interface key')
              : tr('Not set')
        }
        onPress={() => (
          typed.set(props.plain ? masked() : ''),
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
              onPress={() => dismiss(() => open.set(false))}
            />
            <Button label={tr('Save')} onPress={() => keep()} />
          </>
        }
      >
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <TextInput
            value={typed()}
            placeholder={props.hint ?? tr('Paste the key')}
            accessibilityLabel={title()}
            masked={!shownKey()}
            autoCorrect={false}
            autoFocus
            onChange={e => typed.set(e.value)}
            onSubmit={() => keep()}
            style={{flex: 1}}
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
      if (!props.ai) answered();
    }
  };
  return (
    <View
      style={{
        paddingHorizontal: space.lg,
        paddingVertical: space.md,
        gap: space.sm,
        alignItems: 'flex-start',
      }}
    >
      <Button
        label={props.ai ? tr('Test AI interface') : tr('Test translation')}
        icon="playFill"
        variant="primary"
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

/** The row under the models that asks for a name. */
const TYPE_IN = '\u0000type';

/** The model: the endpoint's own list to pick from, or a name typed in
 * when it lists none or can't be reached (`_pickModel`); the button at the
 * row's end only asks for the list. */
function ModelRow() {
  const models = signal<string[] | null>(null);
  const typing = signal(false);
  /** Whether the list is asked for with a name to type at its end. */
  const typed = signal(false);
  const look = async (orType: boolean) => {
    typed.set(orType);
    try {
      const list = await Translate.listModels('', '');
      if (list.length > 0) return models.set(list);
      if (!orType)
        say(tr('The endpoint listed no models; type one in instead'));
    } catch (error) {
      if (!orType) say(error instanceof Error ? error.message : String(error));
    }
    if (orType) typing.set(true);
  };
  return (
    <>
      <SettingRow
        icon="cpu"
        fill
        title={tr('Model')}
        subtitle={aiModel() || tr('Not set')}
        onPress={() => void look(true)}
      >
        <Button
          label={tr('Get the model list from the endpoint')}
          icon="listDashes"
          iconOnly
          variant="ghost"
          onPress={() => void look(false)}
        />
      </SettingRow>
      <If when={models()}>
        {list => (
          <SelectDialog
            title={tr('Model')}
            items={[
              ...list().map(name => ({value: name, title: name})),
              ...(typed()
                ? [{value: TYPE_IN, title: `${tr('Model name')}…`}]
                : []),
            ]}
            value={aiModel()}
            onChange={name =>
              name === TYPE_IN
                ? typing.set(true)
                : useTranslationConfig({aiModel: name})
            }
            onDone={() => models.set(null)}
          />
        )}
      </If>
      <If when={typing()}>
        <ModelTyping onDone={() => typing.set(false)} />
      </If>
    </>
  );
}

/** Types a model's name. */
function ModelTyping(props: {onDone: () => void}) {
  return (
    <Prompt
      title={tr('Model')}
      label={tr('Model')}
      hint={aiPreset().model || tr('Model name')}
      confirm={tr('Save')}
      initial={text('aiModel')}
      onDone={typed => {
        props.onDone();
        if (typed !== undefined) useTranslationConfig({aiModel: typed.trim()});
      }}
    />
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
              onPress={() => dismiss(() => open.set(false))}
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
            smoothWheel={smoothWheel()}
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
