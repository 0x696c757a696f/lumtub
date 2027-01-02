import {computed, type JSX, Scroll, signal, Text, View} from 'nsh';
import {KnownImport, Learning, type PackRow} from 'lumtub-native';
import {DATA_NOTICE, PRIVACY_EN, PRIVACY_ZH} from '../app/learning-notices';
import {language, tr, trMessage} from '../app/l10n';
import {navigate} from '../app/nav';
import {touchFirst} from '../app/form';
import {askLearning, buyLearningPack} from '../app/learning-buy';
import {downloadPack, learningState, refreshLearning} from '../app/learning';
import {levelIn} from '../app/learning-study';
import {showLocked} from '../app/learning-buy';
import {
  blurSecondary,
  learningMode,
  pauseEachLine,
  useSwitch,
} from '../app/preferences';
import {say} from '../app/say';
import {
  smoothWheel,
  dismiss,
  AlertDialog,
  Button,
  Icon,
  Modal,
  space,
  Spinner,
  TextField,
  type PickerItem,
  type,
} from '../ui';
import {pickWordList} from './known-import';
import {type Entry} from './setting-section';
import {type Below, DialogNote, SettingRow, SwitchRow} from './setting-tiles';
import {KeyRow} from './translation-settings';

/** The dictionaries' languages: name and the letters on its tile. */
const PACK_NAMES: Record<string, [string, string]> = {
  zh: ['Chinese', '中'],
  en: ['English', 'En'],
  ja: ['Japanese', 'あ'],
  ko: ['Korean', '한'],
  es: ['Spanish', 'Es'],
  fr: ['French', 'Fr'],
  de: ['German', 'De'],
  it: ['Italian', 'It'],
  ru: ['Russian', 'Ру'],
  pt: ['Portuguese', 'Pt'],
  pl: ['Polish', 'Pl'],
};

/** The English levels, easiest first, by the exam they come from and
 * where its list ends on the CEFR scale (`EnglishLevel`). */
const ENGLISH_LEVELS: [string, string][] = [
  ['Middle school', 'A2'],
  ['High school', 'B1'],
  ['CET-4', 'B1+'],
  ['CET-6', 'B2'],
  ['Postgraduate exam', 'B2+'],
  ['TOEFL / IELTS', 'C1'],
  ['GRE', 'C2'],
];

export const packName = (code: string) => tr(PACK_NAMES[code]?.[0] ?? code);

/** The language's own sample, so its tile reads at a glance. */
export const packSample = (code: string) => PACK_NAMES[code]?.[1] ?? '';

/** A level of English as the learner reads it (`englishLearnerLevel`). */
export const englishName = (index: number) =>
  language().startsWith('zh')
    ? tr(
        '{0} (about {1})',
        ENGLISH_LEVELS[index][1],
        tr(ENGLISH_LEVELS[index][0]),
      )
    : ENGLISH_LEVELS[index][1];

/** The level's name on its language's scale (`_levelTestName`); [level]
 * counts from 1, for English too. */
export function levelText(language: string, level: number): string {
  const names = Learning.levelNames(language);
  return language === 'en'
    ? englishName(Math.min(Math.max(level - 1, 0), 6))
    : language === 'ko'
      ? tr(names[level - 1] ?? '')
      : (names[level - 1] ?? '');
}

/** The learner's own level in [language]; empty while not known. */
export function ownLevel(language: string): string {
  const level = levelIn(language);
  if (level < 0) return '';
  return levelText(language, language === 'en' ? level + 1 : level);
}

/** What the settings show for the pack in one line (`learningSummary`). */
function summary(): string {
  const s = learningState();
  return s.licensed
    ? tr('Licensed to {0}', s.licenseName || '—')
    : tr('Tap words for meanings, pinyin, vocabulary book, Anki export');
}

/** Where the free trial stands (`learningTrialLine`, `learningTrialOffer`). */
function trialLine(): string {
  const s = learningState();
  if (s.trialTotalLeft >= 30 && s.trialLeft >= 3)
    return tr(
      'Free to try: everything on for the first {0} word lookups, then {1} a day, no account',
      30,
      3,
    );
  return s.inTrial
    ? tr(
        'Free trial: everything on for {0} more word lookups, then {1} a day. Buy once to keep it all.',
        s.trialTotalLeft,
        3,
      )
    : tr(
        'Trial over. Free today: {0} of {1} word lookups left. Buy once to turn everything back on.',
        s.trialLeft,
        3,
      );
}

/** Why the pack is stopped on this device (`LearningHome`). */
export function stopped(reason: string): string {
  switch (reason) {
    case 'revoked':
      return tr(
        'This code has been revoked because it was shared publicly. If you bought it, write to the author with your order number.',
      );
    case 'refunded':
      return tr(
        'This order was refunded, so the learning pack is off. Your vocabulary book stays on this device and can still be exported.',
      );
    case 'devices':
      return tr(
        'This device was removed from the code, which is now on as many devices as it allows. Remove one you no longer use to use it here.',
      );
    default:
      return tr(
        'The license server could not be reached since the code was entered. Connect to the internet and open Lumtub again.',
      );
  }
}

/** How a dictionary stands, in words. */
export function packStatus(pack: PackRow): string {
  switch (pack.state) {
    case 'missing':
      return tr('Not downloaded');
    case 'downloading':
      return pack.progress < 0
        ? tr('Downloading…')
        : tr('Downloading… {0}%', Math.round(pack.progress * 100));
    case 'loading':
      return tr('Loading…');
    case 'failed':
      return tr('Failed: {0}', trMessage(pack.error));
    default:
      return tr('Ready');
  }
}

/** What can be done with a dictionary: got, thrown away, or waited for. */
export function PackAction(props: {pack: PackRow}) {
  const p = () => props.pack;
  const busy = () => p().state === 'downloading' || p().state === 'loading';
  return (
    <>
      <If when={busy()}>
        <Spinner size={20} />
      </If>
      <If
        when={!busy() && (p().state === 'ready' || p().state === 'downloaded')}
      >
        <Button
          label={tr('Delete')}
          icon="trash"
          iconOnly
          variant="ghost"
          onPress={() => (Learning.delete(p().language), refreshLearning())}
        />
      </If>
      <If when={p().state === 'missing' || p().state === 'failed'}>
        <Button
          label={tr('Download')}
          icon={learningState().unlocked ? 'downloadSimple' : 'lock'}
          iconOnly
          variant="ghost"
          onPress={() =>
            learningState().unlocked
              ? void downloadPack(p().language)
              : showLocked()
          }
        />
      </If>
    </>
  );
}

/** A dictionary's row: its language, how it stands and what to do with it. */
function PackLine(props: {pack: PackRow}) {
  const p = () => props.pack;
  return (
    <SettingRow
      icon="translate"
      leading={
        <Text
          class="text-foreground"
          style={{
            fontSize: type.title,
            fontWeight: '600',
            width: 24,
            textAlign: 'center',
          }}
        >
          {packSample(p().language)}
        </Text>
      }
      title={packName(p().language)}
      subtitle={packStatus(p())}
    >
      <PackAction pack={p()} />
    </SettingRow>
  );
}

/** Brings an exam word list in as the learner's own levels for
 * [language] (`_importLevelList`). */
async function ownList(language: string): Promise<void> {
  if (!learningState().unlocked) return showLocked();
  const text = await pickWordList();
  if (text === undefined) return;
  try {
    say(
      tr(
        '{0} words with their levels brought in',
        await KnownImport.levelsFromList(text, language),
      ),
    );
  } catch (e) {
    say(trMessage(e));
  }
  refreshLearning();
}

/** The license code, typed in a dialog (`enterLicenseCode`). */
export function LicenseDialog(props: {open: boolean; onClose: () => void}) {
  const typed = signal('');
  const problem = signal('');
  const busy = signal(false);
  const check = async () => {
    busy.set(true);
    const result = await Learning.enterLicense(typed());
    busy.set(false);
    refreshLearning();
    const code = typed();
    if (result === 'ok' || result === 'offline' || result === 'devices')
      return dismiss(() => {
        typed.set('');
        problem.set('');
        props.onClose();
        if (result === 'devices') askLearning({name: 'devices', code});
      });
    problem.set(
      result !== 'revoked'
        ? tr(
            'This license code is not valid. Copy the whole code and try again.',
          )
        : learningState().lastRefunded
          ? tr(
              'This order was refunded, so the learning pack is off. Your vocabulary book stays on this device and can still be exported.',
            )
          : tr(
              'This code has been revoked because it was shared publicly. If you bought it, write to the author with your order number.',
            ),
    );
  };
  return (
    <Modal
      as="panel"
      open={props.open}
      title={tr('Enter license code')}
      width={488}
      onClose={props.onClose}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(props.onClose)}
          />
          <Button
            label={tr('OK')}
            variant="primary"
            busy={busy()}
            disabled={typed().trim().length === 0}
            onPress={() => void check()}
          />
        </>
      }
    >
      <TextField
        bare
        label={tr('License')}
        value={typed()}
        placeholder="LT…"
        lines={3}
        most={5}
        error={problem()}
        autoFocus
        onChange={typed.set}
      />
    </Modal>
  );
}

/** The learning pack: its license, the free trial and the dictionaries
 * (lib/ui/learning/learning_home.dart). */
function PackRows() {
  const open = signal(false);
  const entering = signal(false);
  const remove = async () => {
    const answer = await AlertDialog.show({
      title: tr('Remove the license from this device?'),
      description: '',
      actions: [
        {id: 'cancel', label: tr('Cancel'), role: 'cancel'},
        {id: 'remove', label: tr('Remove'), role: 'destructive'},
      ],
      closeOnEscape: true,
    });
    if (answer.action !== 'remove') return;
    await Learning.removeLicense();
    refreshLearning();
  };
  return (
    <>
      <SettingRow
        icon="graduationCap"
        title={tr('Learning pack')}
        subtitle={summary()}
        onPress={() => open.set(true)}
      />
      <Modal
        open={open()}
        title={tr('Learning pack')}
        width={520}
        onClose={() => open.set(false)}
        actions={
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(() => open.set(false))}
          />
        }
      >
        <Scroll
          smoothWheel={smoothWheel()}
          style={{flexShrink: 1}}
          contentStyle={{gap: space.md}}
        >
          <If when={learningState().licenseStopped}>
            <View
              role="alert"
              style={{
                flexDirection: 'row',
                gap: space.sm,
                alignItems: 'flex-start',
              }}
            >
              <Icon name="key" size={20} tone="destructive" />
              <View style={{flex: 1, gap: 2}}>
                <Text
                  class="text-destructive"
                  style={{fontSize: type.body, fontWeight: '600'}}
                >
                  {tr('The learning pack is stopped on this device')}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {stopped(learningState().stopReason)}
                </Text>
                <If when={learningState().stopReason === 'devices'}>
                  <View style={{flexDirection: 'row'}}>
                    <Button
                      label={tr('Devices')}
                      icon="key"
                      onPress={() => askLearning({name: 'devices', code: ''})}
                    />
                  </View>
                </If>
              </View>
            </View>
          </If>
          <If
            when={learningState().licensed}
            else={
              <View style={{gap: space.sm}}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {trialLine()}
                </Text>
                <View
                  style={{
                    flexDirection: 'row',
                    flexWrap: 'wrap',
                    gap: space.sm,
                  }}
                >
                  <Button
                    label={tr('Buy the learning pack')}
                    icon="sparkle"
                    variant="primary"
                    onPress={() => void buyLearningPack()}
                  />
                  <Button
                    label={tr('I bought it: unlock')}
                    icon="key"
                    onPress={() => askLearning({name: 'claim'})}
                  />
                  <Button
                    label={tr('Have a license code? Enter it')}
                    icon="key"
                    onPress={() => entering.set(true)}
                  />
                </View>
              </View>
            }
          >
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
              }}
            >
              <View style={{flex: 1}}>
                <Text
                  class="text-foreground"
                  style={{fontSize: type.body, fontWeight: '500'}}
                >
                  {tr('Licensed to {0}', learningState().licenseName || '—')}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {tr(
                    'Unlocked on {0}',
                    learningState().licenseIssued.slice(0, 10),
                  )}
                </Text>
              </View>
              <Button
                label={tr('Devices')}
                icon="key"
                variant="ghost"
                onPress={() => askLearning({name: 'devices', code: ''})}
              />
              <Button
                label={tr('Remove')}
                icon="trash"
                variant="secondary"
                onPress={() => void remove()}
              />
            </View>
          </If>
          <Text
            class="text-foreground"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {tr('Dictionaries')}
          </Text>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr(
              'Download the languages you watch; then everything works offline',
            )}
          </Text>
          <Each of={learningState().packs} key={(p: PackRow) => p.language}>
            {p => <PackLine pack={p()} />}
          </Each>
        </Scroll>
      </Modal>
      <LicenseDialog open={entering()} onClose={() => entering.set(false)} />
    </>
  );
}

/** A notice in a dialog: [text] selectable, with a Close button. */
function NoticeRow(props: {
  icon: 'info' | 'shieldWarning';
  title: string;
  subtitle: string;
  text: () => string;
}) {
  const open = signal(false);
  return (
    <>
      <SettingRow
        icon={props.icon}
        title={props.title}
        subtitle={props.subtitle}
        onPress={() => open.set(true)}
      />
      <Modal
        as="panel"
        open={open()}
        title={props.title}
        width={608}
        onClose={() => open.set(false)}
        actions={
          <Button
            label={tr('Close')}
            variant="ghost"
            onPress={() => dismiss(() => open.set(false))}
          />
        }
      >
        <Text
          class="text-foreground select-text"
          style={{fontSize: type.caption}}
        >
          {props.text()}
        </Text>
      </Modal>
    </>
  );
}

/** Under the levels of a language without an official list: where they come
 * from, and the learner's own list in their place (`pickLanguageLevel`). */
function OwnLevels(props: {
  language: string;
  after: (then: () => void) => void;
}) {
  const own = () => KnownImport.ownLevels(props.language);
  return (
    <>
      <If when={own() >= 0}>
        <DialogNote
          text={
            own() > 0
              ? tr(
                  'Levels come from your own list ({0} words) first, then the estimate.',
                  own(),
                )
              : tr(
                  'Estimated from how often words are used: a guide, not an official CEFR list.',
                )
          }
        />
        <SettingRow
          icon="fileArrowUp"
          title={tr('Use my own exam word list…')}
          subtitle={tr(
            'A text or CSV file: the word, then its level (A1 to C2)',
          )}
          onPress={() => props.after(() => void ownList(props.language))}
        />
        <If when={own() > 0}>
          <SettingRow
            icon="trash"
            title={tr('Remove my word list')}
            onPress={() =>
              props.after(() => {
                KnownImport.forgetLevels(props.language);
                refreshLearning();
              })
            }
          />
        </If>
      </If>
      <If when={!Learning.hasLevels(props.language)}>
        <DialogNote
          text={tr(
            'The word levels are still downloading; words are marked once they are here.',
          )}
        />
      </If>
    </>
  );
}

/** A choice of the pack, picked from a list. */
function PickRow(props: {
  icon: 'speakerHigh' | 'translate' | 'graduationCap';
  title: string;
  subtitle: string;
  items: PickerItem[];
  value: string;
  onChange: (value: string) => void;
  below?: Below;
}) {
  return (
    <SettingRow
      icon={props.icon}
      title={props.title}
      subtitle={props.subtitle}
      pick={{
        items: props.items,
        value: props.value,
        onChange: props.onChange,
        below: props.below,
      }}
    />
  );
}

/** A yes or no choice of the pack; [locked] ones need the pack
 * (`showLearningLocked`). */
function FlagRow(props: {
  icon: 'pauseCircle' | 'subtitles' | 'ear' | 'palette';
  flag: string;
  title: string;
  subtitle: string;
  checked: boolean;
  locked?: boolean;
}) {
  return (
    <SwitchRow
      icon={props.icon}
      title={props.title}
      subtitle={props.subtitle}
      checked={props.checked}
      onChange={on => {
        if (props.locked && !learningState().unlocked) return showLocked();
        Learning.setFlag(props.flag, on);
        refreshLearning();
      }}
    />
  );
}

const VOICES = [
  {
    value: 'edge',
    title: () =>
      tr(
        "Edge's online voices: natural, free, nothing to set up; the computer's voice when they can't be reached",
      ),
  },
  {
    value: 'system',
    title: () => tr("This computer's voices, offline and free"),
  },
  {
    value: 'azure',
    title: () => tr('Azure neural voices, with your own key'),
  },
  {
    value: 'google',
    title: () => tr('Google Cloud voices, with your own key'),
  },
];
const MEANINGS = [
  {
    value: 'chineseFirst',
    title: () => tr('Chinese first, a few English ones below'),
  },
  {value: 'chinese', title: () => tr('Chinese only')},
  {value: 'english', title: () => tr('English only')},
];

/** The level in a language other than English: its names, easiest first. */
function levelItems(code: string): PickerItem[] {
  if (code === 'en')
    return [
      {value: '-1', title: tr("Don't mark hard words")},
      ...ENGLISH_LEVELS.map((_, i) => ({
        value: String(i),
        title: englishName(i),
        detail:
          i === ENGLISH_LEVELS.length - 1
            ? tr('Only rare words stand out')
            : tr('Words from later lists stand out'),
      })),
    ];
  return [
    {value: '0', title: tr("Don't mark hard words")},
    ...Learning.levelNames(code).map((name, i, names) => ({
      value: String(i + 1),
      title: code === 'ko' ? tr(name) : name,
      detail:
        i === names.length - 1 ? tr('Only rare words stand out') : undefined,
    })),
  ];
}

/** The choice of the learner's level in [code] (`pickLanguageLevel`). */
export function levelPick(code: string) {
  const s = learningState();
  return {
    items: levelItems(code),
    value: String(
      code === 'en'
        ? s.englishLevel
        : (s.levels.find(l => l.language === code)?.level ?? 0),
    ),
    onChange: (value: string) => {
      Learning.setLevel(code, Number(value));
      refreshLearning();
    },
    below:
      code === 'en'
        ? undefined
        : ((after => <OwnLevels language={code} after={after} />) as Below),
  };
}

/** Settings › Learning (lib/ui/pages/settings_sections.dart): learning mode, the
 * pack's own settings and pausing after each line. */
export function learningEntries(): Entry[] {
  const words = tr('Learning');
  const entry = (title: string, row: () => JSX.Element, more = ''): Entry => ({
    title,
    words: `${words} ${more}`,
    row,
  });
  const rows: Entry[] = [
    entry(
      tr('Learning mode'),
      () => (
        <SwitchRow
          icon="graduationCap"
          title={tr('Learning mode')}
          subtitle={
            learningMode()
              ? tr(
                  'Word lookup, readings, the vocabulary book, review and the Learning page',
                )
              : tr(
                  'Off: nothing of the learning features shows or runs. Your words and license are kept.',
                )
          }
          checked={learningMode()}
          onChange={on => useSwitch(learningMode, on)}
        />
      ),
      '学习模式 关闭学习 learning mode off',
    ),
  ];
  if (learningMode()) {
    const s = () => learningState();
    rows.push(
      entry(
        tr('Learning pack'),
        () => <PackRows />,
        '学习包 learning dictionary license 词典 授权码 设备',
      ),
      // A finger has no pointer to rest on a line.
      ...(touchFirst
        ? []
        : [
            entry(
              tr('Pause while the mouse is on a subtitle line'),
              () => (
                <FlagRow
                  icon="pauseCircle"
                  flag="hoverPause"
                  title={tr('Pause while the mouse is on a subtitle line')}
                  subtitle={tr(
                    'Read and tap the words at ease; it plays on when the mouse leaves',
                  )}
                  checked={s().hoverPause}
                />
              ),
              '悬停暂停 鼠标 字幕 hover pause',
            ),
          ]),
      entry(
        tr('Show pinyin and kana above subtitles'),
        () => (
          <FlagRow
            icon="subtitles"
            flag="pinyin"
            title={tr('Show pinyin and kana above subtitles')}
            subtitle={tr(
              'Above each word, on the video and in the subtitle list',
            )}
            checked={s().showPinyin}
          />
        ),
        '拼音 假名 pinyin kana',
      ),
      entry(
        tr('Hard words only'),
        () => (
          <FlagRow
            icon="ear"
            flag="hardWordsOnly"
            title={tr('Hard words only')}
            subtitle={tr(
              'Only the words you may miss by ear are shown; the others wait as gaps you can tap.',
            )}
            checked={s().hardWordsOnly}
            locked
          />
        ),
        '难词 只显示难词 挖空 hard words gaps',
      ),
      entry(
        tr('Show new and learning words'),
        () => (
          <FlagRow
            icon="palette"
            flag="wordStates"
            title={tr('Show new and learning words')}
            subtitle={tr(
              'New words underlined with dots, words in your vocabulary book in green, known words plain',
            )}
            checked={s().wordStates}
            locked
          />
        ),
        '生词 在学 已会 着色 颜色 new learning known words colours',
      ),
      entry(
        tr('Import known words'),
        () => (
          <SettingRow
            icon="fileArrowUp"
            title={tr('Import known words')}
            subtitle={tr('From an Anki deck you have studied, or a word list')}
            onPress={() =>
              learningState().unlocked
                ? askLearning({name: 'known'})
                : showLocked()
            }
          />
        ),
        '导入 已会 熟词 Anki 词表 import known words list',
      ),
      entry(
        tr('Romanization above Korean'),
        () => (
          <FlagRow
            icon="subtitles"
            flag="romanization"
            title={tr('Romanization above Korean')}
            subtitle={tr(
              'Korean words in Latin letters, such as hangugeo above 한국어',
            )}
            checked={s().showRomanization}
          />
        ),
        '韩语 罗马字 romanization',
      ),
      entry(
        tr('Voice for reading words'),
        () => (
          <>
            <PickRow
              icon="speakerHigh"
              title={tr('Voice for reading words')}
              subtitle={VOICES.find(v => v.value === s().voice)?.title() ?? ''}
              items={VOICES.map(v => ({value: v.value, title: v.title()}))}
              value={s().voice}
              onChange={v => (Learning.setVoice(v), refreshLearning())}
              below={() => (
                <DialogNote
                  text={tr(
                    'Azure and Google sound like a person and have a free monthly allowance; you make the key in their consoles. The words go to them to be read.',
                  )}
                />
              )}
            />
            <If when={s().voice === 'azure'}>
              <KeyRow name="azure-tts" label="Azure" title={tr('Azure key')} />
              <KeyRow
                name="azure-tts-region"
                label="Azure"
                title={tr('Azure region, such as westeurope')}
                plain
              />
            </If>
            <If when={s().voice === 'google'}>
              <KeyRow
                name="google-tts"
                label="Google"
                title={tr('Google Cloud key')}
              />
            </If>
          </>
        ),
        '朗读 发音 语音 TTS Azure Google voice',
      ),
      entry(
        tr('Meanings in'),
        () => (
          <PickRow
            icon="translate"
            title={tr('Meanings in')}
            subtitle={
              MEANINGS.find(m => m.value === s().meanings)?.title() ?? ''
            }
            items={MEANINGS.map(m => ({value: m.value, title: m.title()}))}
            value={s().meanings}
            onChange={v => (Learning.setMeanings(v), refreshLearning())}
            below={() => (
              <DialogNote
                text={tr(
                  "A word with no meaning in the chosen language shows the other's.",
                )}
              />
            )}
          />
        ),
        '释义 语言 meanings',
      ),
      entry(
        tr('My English level'),
        () => (
          <PickRow
            icon="graduationCap"
            title={tr('My English level')}
            subtitle={
              s().englishLevel < 0
                ? tr('Hard words are not marked')
                : tr(
                    '{0}. Harder words stand out in color',
                    englishName(s().englishLevel),
                  )
            }
            {...levelPick('en')}
          />
        ),
        '英语水平 难词 CEFR level',
      ),
      entry(
        tr('Find your level in 2 minutes'),
        () => (
          <SettingRow
            icon="chartBar"
            title={tr('Find your level in 2 minutes')}
            subtitle={tr('A quick yes/no word test that sets your level')}
            opens
            onPress={() => navigate({name: 'levelTest'})}
          />
        ),
        '水平测试 测试 定级 level test placement',
      ),
      entry(
        tr('My level in other languages'),
        () => (
          <Each
            of={s().packs.filter(
              p =>
                p.language !== 'en' &&
                p.state === 'ready' &&
                Learning.levelNames(p.language).length > 0,
            )}
            key={(p: PackRow) => p.language}
          >
            {p => {
              const pick = computed(() => levelPick(p().language));
              return (
                <PickRow
                  icon="graduationCap"
                  title={tr('My level in {0}', packName(p().language))}
                  subtitle={
                    pick().value === '0'
                      ? tr('Not set: hard words are not marked')
                      : tr(
                          '{0}. Harder words stand out, easier ones count as known',
                          ownLevel(p().language),
                        )
                  }
                  {...pick()}
                />
              );
            }}
          </Each>
        ),
        '水平 HSK JLPT CEFR level 难词',
      ),
    );
  }
  rows.push(
    entry(
      tr('Pause after each line'),
      () => (
        <SwitchRow
          icon="pauseCircle"
          title={tr('Pause after each line')}
          checked={pauseEachLine()}
          onChange={on => useSwitch(pauseEachLine, on)}
        />
      ),
      '逐句暂停 line pause',
    ),
    entry(
      tr('Blur the translation'),
      () => (
        <SwitchRow
          icon="eyeSlash"
          title={tr('Blur the translation')}
          subtitle={tr('Hover over the second subtitle or tap it to see it.')}
          checked={blurSecondary()}
          onChange={on => useSwitch(blurSecondary, on)}
        />
      ),
      '模糊译文 blur translation',
    ),
    entry(
      tr('Data sources and licenses'),
      () => (
        <NoticeRow
          icon="info"
          title={tr('Data sources and licenses')}
          subtitle={tr(
            'The dictionaries are open data: who made them and under which license',
          )}
          text={() => DATA_NOTICE}
        />
      ),
      '词典来源 许可 licenses',
    ),
    entry(
      tr('Activation and privacy'),
      () => (
        <NoticeRow
          icon="shieldWarning"
          title={tr('Activation and privacy')}
          subtitle={tr(
            'What the license server keeps, for how long, and how to have it deleted',
          )}
          text={() => (language().startsWith('zh') ? PRIVACY_ZH : PRIVACY_EN)}
        />
      ),
      '激活 隐私 GDPR privacy',
    ),
  );
  return rows;
}
