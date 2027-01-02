// 水平测试 (lib/ui/learning/level_test_page.dart): the words a learner
// knows, asked one at a time, and the level they point to.
import {Reveal} from '../ui/Reveal';
import {
  cleanup,
  effect,
  type JSX,
  keymap,
  Scroll,
  signal,
  Text,
  View,
} from 'nsh';
import {Learning, LevelTest, type TestView} from 'lumtub-native';
import {language as interfaceLanguage, tr} from '../app/l10n';
import {refreshLearning} from '../app/learning';
import {levelIn} from '../app/learning-study';
import {back} from '../app/nav';
import {grown, isPhone, textGrowth, touchFirst} from '../app/form';
import {tv} from '../app/tv';
import {
  smoothWheel,
  Button,
  display,
  ErrorBanner,
  Icon,
  inkOf,
  Meter,
  PageBar,
  Pressable,
  space,
  Spinner,
  tint,
  type,
  Plate,
} from '../ui';
import {levelText, ownLevel, packName} from './learning-settings';
import {felt} from '../app/haptics';

/** The widest the page gets, and its result. */
const WIDTH = {page: 680, done: 920};
/** The result's two halves stand beside each other from this width. */
const SPLIT_FROM = 680;

type Stage = 'pick' | 'loading' | 'missing' | 'intro' | 'asking' | 'done';

/** The level as `Learning.setLevel` takes it (`_levelTestSetting`). */
function setting(language: string, level: number): number {
  return language === 'en'
    ? Math.min(Math.max(level - 1, 0), 6)
    : Math.min(Math.max(level, 1), Learning.levelNames(language).length);
}

/** One level's bar and the share of its words known (`_LevelBarRow`). */
function LevelBar(props: {label: string; known: number; reached: boolean}) {
  const share = () => `${Math.round(props.known * 100)}%`;
  /** The bar goes under its level's name with large text. */
  const under = () => textGrowth() > 1.35;
  const bar = () => (
    <Meter
      value={props.known}
      height={8}
      color={props.reached ? undefined : tint('muted-foreground')}
    />
  );
  return (
    <View
      accessible
      accessibilityLabel={`${props.label} ${share()}`}
      style={{gap: space.xs, paddingVertical: space.xs}}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Text
          class="text-foreground"
          style={{
            flex: under() ? 1 : undefined,
            width: under() ? undefined : 128,
            fontSize: type.body,
            lineHeight: 20,
            numberOfLines: 1,
          }}
        >
          {props.label}
        </Text>
        <If when={!under()}>
          <View style={{flex: 1}}>{bar()}</View>
        </If>
        <Text
          class="text-muted-foreground"
          style={{minWidth: 48, fontSize: type.caption, textAlign: 'right'}}
        >
          {share()}
        </Text>
      </View>
      <If when={under()}>{bar()}</If>
    </View>
  );
}

/** A heading of the page, larger on a TV. */
function Heading(props: {text: string}) {
  return (
    <Text
      role="header"
      class="text-foreground"
      style={{
        fontSize: tv() ? display.sm : type.titleLarge,
        fontWeight: '700',
      }}
    >
      {props.text}
    </Text>
  );
}

/** The languages that have a test, each with the level set in it (`_pick`). */
function Languages(props: {
  codes: string[];
  main: (focus: () => void) => void;
  onPick: (code: string) => void;
}) {
  const now = (code: string) => {
    const level = ownLevel(code);
    return level && tr('Now: {0}', level);
  };
  return (
    <View style={{gap: space.sm}}>
      <View style={{paddingBottom: space.xs}}>
        <Heading text={tr('Which language?')} />
      </View>
      <Each of={props.codes}>
        {(code, i) => (
          <View
            class="bg-low rounded-(--radius-lg) border border-border"
            style={{overflow: 'hidden'}}
          >
            <Pressable
              accessibilityLabel={packName(code())}
              focus={i() === 0 ? props.main : undefined}
              onPress={() => props.onPick(code())}
              style={{
                minHeight: tv() ? 64 : 54,
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.lg,
                paddingHorizontal: tv() ? space.xl : space.lg,
                paddingVertical: space.xs,
              }}
            >
              <Icon name="translate" size={tv() ? 24 : 20} tone="primary" />
              <View style={{flex: 1}}>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: tv() ? type.title : type.body,
                    fontWeight: '600',
                  }}
                >
                  {packName(code())}
                </Text>
                <If when={now(code())}>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.caption}}
                  >
                    {now(code())}
                  </Text>
                </If>
              </View>
              <Icon
                name="caretRight"
                size={tv() ? 20 : 16}
                tone="muted-foreground"
              />
            </Pressable>
          </View>
        )}
      </Each>
    </View>
  );
}

/** The test is not here and could not be fetched (`_note`). */
function Missing(props: {
  main: (focus: () => void) => void;
  onRetry: () => void;
}) {
  return (
    <Plate style={{alignSelf: 'center'}}>
      <View
        role="alert"
        style={{alignItems: 'center', padding: tv() ? space.xl : space.lg}}
      >
        <Icon
          name="warningCircle"
          size={tv() ? 44 : 36}
          tone="muted-foreground"
        />
        <Text
          class="text-foreground"
          style={{
            marginTop: space.md,
            marginBottom: space.lg,
            fontSize: tv() ? type.title : type.body,
            textAlign: 'center',
          }}
        >
          {tr(
            'The test could not be downloaded. Check the connection and try again.',
          )}
        </Text>
        <Button
          label={tr('Try again')}
          variant="primary"
          height={tv() ? undefined : 44}
          focus={props.main}
          onPress={props.onRetry}
        />
      </View>
    </Plate>
  );
}

/** What the test is, before it starts (`_intro`). */
function Intro(props: {
  beta: boolean;
  main: (focus: () => void) => void;
  onStart: () => void;
}) {
  const mark = () => (tv() ? 52 : 44);
  return (
    <Plate pad={tv() ? space.xxl : space.xxl + space.xs}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <View
          accessible={false}
          style={{
            width: mark(),
            height: mark(),
            borderRadius: mark() / 2,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundColor: tint('primary', 0.12),
          }}
        >
          <Icon name="chartBar" size={mark() / 2} tone="primary" />
        </View>
        <View style={{flex: 1}}>
          <Heading text={tr('About 30 words, 1 to 2 minutes')} />
        </View>
      </View>
      <Text
        class="text-foreground"
        style={{
          marginTop: space.xs,
          fontSize: tv() ? type.title : type.body,
          lineHeight: (tv() ? type.title : type.body) * 1.55,
        }}
      >
        {tr(
          "Choose Know it only for words whose meaning you know. About a third are made up: saying you know one lowers your result, so don't guess.",
        )}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{
          fontSize: tv() ? type.body : type.caption,
          lineHeight: (tv() ? type.body : type.caption) * 1.5,
        }}
      >
        {tr(
          'Every test draws new words. The result is approximate, from words alone, not an exam grade.',
        )}
      </Text>
      <If when={props.beta}>
        <View
          class="bg-raised rounded-(--radius) border border-border"
          style={{padding: space.md}}
        >
          <Text style={{fontSize: type.caption, color: inkOf('hard')}}>
            {tr(
              'Beta: the made-up words in this language have not been checked by native speakers yet.',
            )}
          </Text>
        </View>
      </If>
      <View
        style={{
          marginTop: space.md,
          alignItems: isPhone() ? 'stretch' : 'flex-end',
        }}
      >
        <Button
          label={tr('Start the test')}
          variant="primary"
          height={48}
          focus={props.main}
          onPress={felt(props.onStart)}
        />
      </View>
    </Plate>
  );
}

/** A word to answer, with how far the test is above it (`_asking`). */
function Asking(props: {
  view: TestView;
  /** Gives the caller the focus of Know it on a TV. */
  main: (focus: () => void) => void;
  onAnswer: (yes: boolean) => void;
  onUndo: () => void;
}) {
  const shown = () => {
    const traditional = ['zh-Hant', 'zh-HK'].includes(interfaceLanguage());
    return (traditional && props.view.traditional) || props.view.word;
  };
  const size = () => (tv() ? 58 : isPhone() ? 40 : 48);
  const width = signal(0);
  /** A long word made smaller to stand on one line (`FittedBox`): its
   * width, measured at [size], against the room there is. */
  const wide = signal(0);
  const fitted = () =>
    wide() > width() && width() > 0
      ? Math.floor((size() * width()) / wide())
      : size();
  /** Large text on a phone has the two answers under each other. */
  const stacked = () => isPhone() && textGrowth() > 1.5;
  return (
    <View style={{flex: 1, gap: space.lg}}>
      <Plate
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          paddingVertical: tv() ? space.md : space.sm,
        }}
      >
        <View style={{flex: 1}}>
          <Meter value={props.view.progress} />
        </View>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, fontWeight: '500'}}
        >{`${Math.round(props.view.progress * 100)}%`}</Text>
        <Button
          label={tr('Back one word (Backspace)')}
          icon="arrowCounterClockwise"
          iconOnly
          iconSize={tv() ? 22 : 18}
          variant="ghost"
          disabled={props.view.answered === 0}
          onPress={felt(props.onUndo)}
        />
      </Plate>
      <Plate
        pad={tv() ? space.xxl : space.xl}
        style={{flex: 1, alignItems: 'center', justifyContent: 'center'}}
      >
        <View
          role="alert"
          accessibilityLabel={shown()}
          style={{width: '100%', alignItems: 'center'}}
          onLayout={e => width.set(e.bounds.size.width)}
        >
          <Each of={[props.view.word]} key={w => w}>
            {() => (
              <Reveal>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: fitted(),
                    fontWeight: '700',
                    numberOfLines: 1,
                  }}
                >
                  {shown()}
                </Text>
              </Reveal>
            )}
          </Each>
          {/* Measures the word at its full size. */}
          <View
            accessible={false}
            style={{position: 'absolute', opacity: 0, width: 4000}}
          >
            <View
              style={{alignSelf: 'flex-start'}}
              onLayout={e => wide.set(e.bounds.size.width)}
            >
              <Text
                style={{fontSize: size(), fontWeight: '700', numberOfLines: 1}}
              >
                {shown()}
              </Text>
            </View>
          </View>
        </View>
      </Plate>
      <Plate pad={tv() ? space.lg : space.md}>
        <View
          style={{
            flexDirection: stacked() ? 'column' : 'row',
            gap: tv() ? space.lg : stacked() ? space.sm : space.md,
          }}
        >
          <Each of={stacked() ? [true, false] : [false, true]}>
            {knows => (
              <View style={{flex: stacked() ? undefined : 1}}>
                <Button
                  label={knows() ? tr('Know it') : tr("Don't know")}
                  variant={knows() ? 'primary' : undefined}
                  height={52}
                  focus={knows() ? props.main : undefined}
                  onPress={felt(() => props.onAnswer(knows()))}
                />
              </View>
            )}
          </Each>
        </View>
        <If when={!touchFirst && !tv()}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, textAlign: 'center'}}
          >
            {tr("Keys: ← or F don't know, → or J know it")}
          </Text>
        </If>
      </Plate>
    </View>
  );
}

/** The level the words point to, and how many were known at each
 * (`_done`). */
function Result(props: {
  language: string;
  view: TestView;
  /** The level is the learner's already. */
  kept: boolean;
  main: (focus: () => void) => void;
  onKeep: () => void;
  onAgain: () => void;
}) {
  const width = signal(0);
  const beside = () => width() >= grown(SPLIT_FROM, 1.3);
  const mine = () => levelText(props.language, Math.max(1, props.view.level));
  const headline = () => {
    if (props.view.level === 0)
      return tr('Below {0}', levelText(props.language, 1));
    // "约等于 B1+（约四级）" would say "about" twice.
    return props.language === 'en' && interfaceLanguage().startsWith('zh')
      ? mine()
      : tr('About {0}', mine());
  };
  const summary = () => (
    <View style={{flex: beside() ? 11 : undefined}}>
      <Text
        class="text-primary"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {tr('Your result')}
      </Text>
      <Text
        role="header"
        class="text-foreground"
        style={{
          marginTop: space.xs,
          fontSize: tv() ? display.md : display.lg,
          fontWeight: '700',
        }}
      >
        {headline()}
      </Text>
      <Text
        class="text-muted-foreground"
        style={{marginTop: space.sm, fontSize: tv() ? type.title : type.body}}
      >
        {tr(
          'Score {0}%: the words you know, minus the made-up words you said you know',
          Math.round(props.view.score * 100),
        )}
      </Text>
      <If when={props.view.unreliable}>
        <View style={{marginTop: space.md}}>
          <ErrorBanner
            text={tr(
              'You said you know {0}% of the made-up words, so this result is likely too high. Try again and choose Know it only when you know the meaning.',
              Math.round(props.view.falseAlarms * 100),
            )}
          />
        </View>
      </If>
      <Text
        class="text-muted-foreground"
        style={{
          marginTop: space.lg,
          fontSize: type.caption,
          lineHeight: type.caption * 1.5,
        }}
      >
        {tr(
          'Words above your level stand out in subtitles, and words at or below it count as known. You can change it any time in Learning settings.',
        )}
      </Text>
      <View
        style={{
          marginTop: space.xl,
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: space.sm,
        }}
      >
        <Button
          label={props.kept ? tr('Done') : tr('Use {0} as my level', mine())}
          icon={props.kept ? 'check' : undefined}
          variant="primary"
          height={48}
          focus={props.main}
          onPress={() => (props.kept ? back() : felt(props.onKeep)())}
        />
        <Button
          label={tr('Test again')}
          height={48}
          onPress={felt(props.onAgain)}
        />
      </View>
    </View>
  );
  const levels = () => (
    <View style={{flex: beside() ? 9 : undefined}}>
      <Text
        role="header"
        class="text-foreground"
        style={{
          marginBottom: space.md,
          fontSize: type.body,
          fontWeight: '700',
        }}
      >
        {tr('Words you know at each level')}
      </Text>
      <Each of={props.view.levels}>
        {level => (
          <LevelBar
            label={levelText(props.language, level())}
            known={props.view.known[level() - 1] ?? 0}
            reached={level() <= props.view.level}
          />
        )}
      </Each>
    </View>
  );
  return (
    <Plate pad={tv() ? space.xxl : space.xl}>
      <View
        onLayout={e => width.set(e.bounds.size.width)}
        style={{
          flexDirection: beside() ? 'row' : 'column',
          gap: beside() ? space.xxl : space.xl,
        }}
      >
        {summary()}
        <If when={!beside()}>
          <View class="border-t border-border" />
        </If>
        {levels()}
      </View>
    </Plate>
  );
}

/** The vocabulary size test (lib/ui/learning/level_test_page.dart): the
 * language first, then about 30 words each answered Know it or Don't know,
 * and the level they point to, which can be kept as the learner's level. */
export function LevelTestPage(props: {language?: string}) {
  const stage = signal<Stage>(props.language ? 'loading' : 'pick');
  const picked = signal(props.language ?? '');
  const view = signal<TestView | undefined>(undefined);
  const applied = signal(false);
  const beta = signal(false);
  const languages = LevelTest.languages();
  const load = async (code: string) => {
    picked.set(code);
    stage.set('loading');
    const found = await LevelTest.load(code);
    if (found) beta.set(LevelTest.start().beta);
    stage.set(found ? 'intro' : 'missing');
  };
  if (props.language) void load(props.language);
  // A TV's remote waits on the page's main button as the stage changes.
  let focusMain: (() => void) | undefined;
  effect(() => {
    void stage();
    if (!tv()) return;
    const soon = setTimeout(() => focusMain?.(), 0);
    cleanup(() => clearTimeout(soon));
  });
  const main = (focus: () => void) => (focusMain = focus);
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
  const yes = () => answer(true);
  const no = () => answer(false);
  cleanup(
    keymap.bind({
      // A TV's arrows move the remote between the buttons.
      ...(tv() ? undefined : {right: yes, left: no}),
      y: yes,
      j: yes,
      n: no,
      f: no,
      backspace: undo,
    }),
  );
  const level = () => setting(picked(), Math.max(1, view()?.level ?? 1));
  const apply = () => {
    Learning.setLevel(picked(), level());
    refreshLearning();
    applied.set(true);
  };
  const around = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
  /** What stands in the middle of the page, or from its top when taller. */
  const height = signal(0);
  const scrolled = (children: () => JSX.Element, top?: boolean) => (
    <Scroll
      smoothWheel={smoothWheel()}
      style={{flex: 1}}
      contentStyle={{
        minHeight: height(),
        justifyContent: top ? undefined : 'center',
        paddingVertical: around(),
      }}
    >
      {children()}
    </Scroll>
  );
  const body = () => {
    switch (stage()) {
      case 'pick':
        return scrolled(
          () => (
            <Languages
              codes={languages}
              main={main}
              onPick={code => void load(code)}
            />
          ),
          true,
        );
      case 'loading':
        return scrolled(() => (
          <View style={{alignItems: 'center'}}>
            <Spinner label={tr('Loading…')} />
          </View>
        ));
      case 'missing':
        return scrolled(() => (
          <Missing main={main} onRetry={() => void load(picked())} />
        ));
      case 'intro':
        return scrolled(() => (
          <Intro beta={beta()} main={main} onStart={start} />
        ));
      case 'asking':
        return (
          <View style={{flex: 1, paddingVertical: around()}}>
            <If when={view()}>
              {v => (
                <Asking
                  view={v()}
                  main={main}
                  onAnswer={answer}
                  onUndo={undo}
                />
              )}
            </If>
          </View>
        );
      case 'done':
        return scrolled(() => (
          <If when={view()}>
            {v => (
              <Result
                language={picked()}
                view={v()}
                kept={applied() || levelIn(picked()) === level()}
                main={main}
                onKeep={apply}
                onAgain={start}
              />
            )}
          </If>
        ));
    }
  };
  return (
    <View style={{flex: 1}}>
      <PageBar
        title={
          picked() ? tr('{0} level test', packName(picked())) : tr('Level test')
        }
      />
      <View
        style={{flex: 1, alignItems: 'center', paddingHorizontal: around()}}
        onLayout={e => height.set(e.bounds.size.height)}
      >
        <View
          style={{
            flex: 1,
            width: '100%',
            maxWidth:
              (stage() === 'done' ? WIDTH.done : WIDTH.page) - 2 * around(),
          }}
        >
          {/* A stage fades in over the one before. */}
          <Each of={[stage()]} key={s => s}>
            {() => <Reveal fill>{body()}</Reveal>}
          </Each>
        </View>
      </View>
    </View>
  );
}
