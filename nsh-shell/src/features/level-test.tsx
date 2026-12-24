import {cleanup, keymap, resource, Scroll, signal, Text, View} from 'nsh';
import {Learning, LevelTest, type TestView} from 'lumtub-native';
import {language as interfaceLanguage, tr} from '../app/l10n';
import {refreshLearning} from '../app/learning';
import {levelIn} from '../app/learning-study';
import {back} from '../app/nav';
import {atLeast} from '../app/form';
import {
  Button,
  display,
  inkOf,
  Meter,
  Notice,
  PageBar,
  Panel,
  space,
  Spinner,
  type,
} from '../ui';
import {englishName, packName} from './learning-settings';
import {felt} from '../app/haptics';

type Stage = 'pick' | 'loading' | 'missing' | 'intro' | 'asking' | 'done';

/** The level's name on its language's scale (`_levelTestName`); [level]
 * counts from 1, for English too. */
function levelText(language: string, level: number): string {
  const names = Learning.levelNames(language);
  return language === 'en'
    ? englishName(Math.min(Math.max(level - 1, 0), 6))
    : language === 'ko'
      ? tr(names[level - 1] ?? '')
      : (names[level - 1] ?? '');
}

/** The level as `Learning.setLevel` takes it (`_levelTestSetting`). */
function setting(language: string, level: number): number {
  return language === 'en'
    ? Math.min(Math.max(level - 1, 0), 6)
    : Math.min(Math.max(level, 1), Learning.levelNames(language).length);
}

/** One level's bar and the share of its words known. */
function LevelBar(props: {label: string; known: number; reached: boolean}) {
  return (
    <View
      accessibilityLabel={`${props.label} ${Math.round(props.known * 100)}%`}
      style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
    >
      <Text
        class="text-foreground"
        style={{width: 128, fontSize: type.body, numberOfLines: 1}}
      >
        {props.label}
      </Text>
      <View style={{flex: 1}}>
        <Meter
          value={props.known}
          height={8}
          color={props.reached ? undefined : inkOf('hard')}
        />
      </View>
      <Text
        class="text-muted-foreground"
        style={{width: 48, fontSize: type.caption, textAlign: 'right'}}
      >
        {`${Math.round(props.known * 100)}%`}
      </Text>
    </View>
  );
}

/** The vocabulary size test (lib/ui/learning/level_test_page.dart): the language first,
 * then about 30 words each answered Know it or Don't know, and the level
 * they point to, which can be kept as the learner's level. */
export function LevelTestPage(props: {language?: string}) {
  const stage = signal<Stage>(props.language ? 'loading' : 'pick');
  const picked = signal(props.language ?? '');
  const view = signal<TestView | undefined>(undefined);
  const applied = signal(false);
  const beta = signal(false);
  const traditional = () =>
    interfaceLanguage() === 'zh-Hant' || interfaceLanguage() === 'zh-HK';
  const languages = resource(async () => LevelTest.languages());
  const load = async (code: string) => {
    picked.set(code);
    stage.set('loading');
    const found = await LevelTest.load(code);
    if (found) beta.set(LevelTest.start().beta);
    stage.set(found ? 'intro' : 'missing');
  };
  if (props.language) void load(props.language);
  const start = () => {
    applied.set(false);
    const first = LevelTest.start();
    view.set(first);
    stage.set(first.done ? 'missing' : 'asking');
  };
  const answer = (yes: boolean) => {
    if (stage() !== 'asking') return;
    const next = LevelTest.answer(yes);
    view.set(next);
    if (next.done) stage.set('done');
  };
  const undo = () => {
    if (stage() === 'asking' && (view()?.answered ?? 0) > 0)
      view.set(LevelTest.back());
  };
  cleanup(
    keymap.bind({
      right: () => answer(true),
      y: () => answer(true),
      j: () => answer(true),
      left: () => answer(false),
      n: () => answer(false),
      f: () => answer(false),
      backspace: undo,
    }),
  );
  const apply = () => {
    Learning.setLevel(
      picked(),
      setting(picked(), Math.max(1, view()?.level ?? 1)),
    );
    refreshLearning();
    applied.set(true);
  };
  const title = () =>
    picked() ? tr('{0} level test', packName(picked())) : tr('Level test');
  const headline = () => {
    const level = view()?.level ?? 0;
    if (level === 0) return tr('Below {0}', levelText(picked(), 1));
    return picked() === 'en' && interfaceLanguage().startsWith('zh')
      ? levelText(picked(), level)
      : tr('About {0}', levelText(picked(), level));
  };
  const already = () =>
    levelIn(picked()) === setting(picked(), Math.max(1, view()?.level ?? 1));
  return (
    <View style={{flex: 1}}>
      <PageBar title={title()} />
      <Scroll
        style={{flex: 1}}
        contentStyle={{alignItems: 'center', padding: space.xl}}
      >
        <View
          style={{
            width: '100%',
            maxWidth: stage() === 'done' ? 920 : 680,
            gap: space.md,
          }}
        >
          <If when={stage() === 'pick'}>
            <Text
              role="header"
              class="text-foreground"
              style={{fontSize: type.heading, fontWeight: '700'}}
            >
              {tr('Which language?')}
            </Text>
            <Each of={languages() ?? []}>
              {code => (
                <Button
                  label={packName(code())}
                  icon="translate"
                  size="md"
                  onPress={() => void load(code())}
                />
              )}
            </Each>
          </If>
          <If when={stage() === 'loading'}>
            <Spinner label={tr('Loading…')} />
          </If>
          <If when={stage() === 'missing'}>
            <Notice
              failed
              icon="warningCircle"
              title={tr(
                'The test could not be downloaded. Check the connection and try again.',
              )}
              action={{
                label: tr('Try again'),
                onPress: () => void load(picked()),
              }}
            />
          </If>
          <If when={stage() === 'intro'}>
            <Panel>
              <Text
                role="header"
                class="text-foreground"
                style={{fontSize: type.heading, fontWeight: '700'}}
              >
                {tr('About 30 words, 1 to 2 minutes')}
              </Text>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {tr(
                  "Choose Know it only for words whose meaning you know. About a third are made up: saying you know one lowers your result, so don't guess.",
                )}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {tr(
                  'Every test draws new words. The result is approximate, from words alone, not an exam grade.',
                )}
              </Text>
              <If when={beta()}>
                <Text style={{fontSize: type.caption, color: inkOf('hard')}}>
                  {tr(
                    'Beta: the made-up words in this language have not been checked by native speakers yet.',
                  )}
                </Text>
              </If>
              <View style={{alignItems: 'flex-end'}}>
                <Button
                  label={tr('Start the test')}
                  variant="primary"
                  onPress={felt(start)}
                />
              </View>
            </Panel>
          </If>
          <If when={stage() === 'asking' ? view() : undefined}>
            {v => (
              <>
                <Panel>
                  <View
                    style={{
                      flexDirection: 'row',
                      alignItems: 'center',
                      gap: space.md,
                    }}
                  >
                    <View style={{flex: 1}}>
                      <Meter value={v().progress} />
                    </View>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption}}
                    >{`${Math.round(v().progress * 100)}%`}</Text>
                    <Button
                      label={tr('Back one word (Backspace)')}
                      icon="arrowCounterClockwise"
                      iconOnly
                      variant="ghost"
                      size="sm"
                      disabled={v().answered === 0}
                      onPress={felt(undo)}
                    />
                  </View>
                </Panel>
                <Panel>
                  <View
                    accessibilityLabel={v().word}
                    style={{
                      minHeight: 160,
                      alignItems: 'center',
                      justifyContent: 'center',
                    }}
                  >
                    <Text
                      class="text-foreground"
                      style={{
                        fontSize: display.xl,
                        fontWeight: '700',
                        textAlign: 'center',
                      }}
                    >
                      {traditional() && v().traditional
                        ? v().traditional
                        : v().word}
                    </Text>
                  </View>
                </Panel>
                <Panel>
                  <View style={{flexDirection: 'row', gap: space.md}}>
                    <View style={{flex: 1}}>
                      <Button
                        label={tr("Don't know")}
                        onPress={felt(() => answer(false))}
                      />
                    </View>
                    <View style={{flex: 1}}>
                      <Button
                        label={tr('Know it')}
                        variant="primary"
                        onPress={felt(() => answer(true))}
                      />
                    </View>
                  </View>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.caption, textAlign: 'center'}}
                  >
                    {tr("Keys: ← or F don't know, → or J know it")}
                  </Text>
                </Panel>
              </>
            )}
          </If>
          <If when={stage() === 'done' ? view() : undefined}>
            {v => (
              <Panel>
                <View
                  style={{
                    flexDirection: 'row',
                    flexWrap: 'wrap',
                    gap: space.xxl,
                  }}
                >
                  <View
                    style={{flex: 11, minWidth: atLeast(300), gap: space.sm}}
                  >
                    <Text
                      class="text-primary"
                      style={{fontSize: type.body, fontWeight: '600'}}
                    >
                      {tr('Your result')}
                    </Text>
                    <Text
                      role="header"
                      class="text-foreground"
                      style={{fontSize: display.lg, fontWeight: '700'}}
                    >
                      {headline()}
                    </Text>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.body}}
                    >
                      {tr(
                        'Score {0}%: the words you know, minus the made-up words you said you know',
                        Math.round(v().score * 100),
                      )}
                    </Text>
                    <If when={v().unreliable}>
                      <Text
                        style={{fontSize: type.body, color: inkOf('forgot')}}
                      >
                        {tr(
                          'You said you know {0}% of the made-up words, so this result is likely too high. Try again and choose Know it only when you know the meaning.',
                          Math.round(v().falseAlarms * 100),
                        )}
                      </Text>
                    </If>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.caption}}
                    >
                      {tr(
                        'Words above your level stand out in subtitles, and words at or below it count as known. You can change it any time in Learning settings.',
                      )}
                    </Text>
                    <View
                      style={{
                        flexDirection: 'row',
                        flexWrap: 'wrap',
                        gap: space.sm,
                        paddingTop: space.md,
                      }}
                    >
                      <If
                        when={applied() || already()}
                        else={
                          <Button
                            label={tr(
                              'Use {0} as my level',
                              levelText(picked(), Math.max(1, v().level)),
                            )}
                            variant="primary"
                            onPress={felt(apply)}
                          />
                        }
                      >
                        <Button
                          label={tr('Done')}
                          icon="check"
                          variant="primary"
                          onPress={() => back()}
                        />
                      </If>
                      <Button label={tr('Test again')} onPress={felt(start)} />
                    </View>
                  </View>
                  <View
                    style={{flex: 9, minWidth: atLeast(260), gap: space.sm}}
                  >
                    <Text
                      role="header"
                      class="text-foreground"
                      style={{fontSize: type.body, fontWeight: '700'}}
                    >
                      {tr('Words you know at each level')}
                    </Text>
                    <Each of={v().levels}>
                      {(level, i) => (
                        <LevelBar
                          label={levelText(picked(), level())}
                          known={v().known[i()] ?? 0}
                          reached={level() <= v().level}
                        />
                      )}
                    </Each>
                  </View>
                </View>
              </Panel>
            )}
          </If>
        </View>
      </Scroll>
    </View>
  );
}
