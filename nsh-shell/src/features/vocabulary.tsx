// 生词本 (lib/ui/learning/learning_page.dart `_VocabularyPage`): the words
// and lines saved, under an overview of how they are learnt.
import {
  effect,
  List,
  type ListRef,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {PageAway} from '../app/page-away';
import {type BookCard, LearningExport, Reviews} from 'lumtub-native';
import {saveExport} from '../app/save-export';
import {tr, trFileMessage} from '../app/l10n';
import {sentToAnki} from '../app/learning-anki';
import {showLocked} from '../app/learning-buy';
import {learningState, refreshLearning} from '../app/learning';
import {say} from '../app/say';
import {clockOffset, refreshReview, watchMoment} from '../app/learning-study';
import {isPhone, PHONE_BELOW, textGrowth} from '../app/form';
import {felt, tick} from '../app/haptics';
import {tv} from '../app/tv';
import {
  Button,
  Choice,
  Icon,
  Notice,
  OnOff,
  PageBar,
  Panel,
  Pressable,
  SearchField,
  space,
  type,
  smoothWheel,
} from '../ui';
import {momentOf, showSavedWord} from './saved-word';
import {bookLanguage, VocabularyOverview} from './vocabulary-overview';

/** About how tall a word is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 118;
/** The widest the page's content gets, and from where its overview has two
 * cards beside each other. */
const WIDEST = 1200;
const PAIRS_FROM = 900;
/** The height of the filters, and the width of the search beside the
 * title: on a TV, and elsewhere. */
const FILTER = 36;
const SEARCH = {tv: 320, width: 260};

/** A word or saved line of the book, which opens its card, with what can
 * be done with it (`_wordTile`, `_lineTile`). */
function WordRow(props: {card: BookCard; onChange: () => void}) {
  const w = () => props.card;
  /** Whether what can be done with it stands under it. */
  const under = () =>
    w().line ? isPhone() || textGrowth() > 1.35 : textGrowth() > 1.45;
  const quiet = (text: string, size: number, lines: number) => (
    <If when={text}>
      <Text
        class="text-muted-foreground"
        style={{fontSize: size, numberOfLines: lines}}
      >
        {text}
      </Text>
    </If>
  );
  return (
    <View
      class="bg-calm rounded-(--radius-lg) border border-border"
      style={{overflow: 'hidden'}}
    >
      <Pressable
        accessibilityLabel={w().word}
        onPress={() => showSavedWord(w())}
        style={{
          flexDirection: under() ? 'column' : 'row',
          alignItems: under() ? 'stretch' : 'flex-start',
          gap: under() ? space.xs : space.sm,
          paddingHorizontal: tv() ? space.xl : space.lg,
          paddingVertical: tv() ? space.lg : space.md,
        }}
      >
        <View style={{flex: under() ? undefined : 1, gap: space.xs}}>
          <Text
            class="text-foreground"
            style={{
              fontSize: tv() && !w().line ? type.titleLarge : type.title,
              fontWeight: w().line ? '600' : '700',
              numberOfLines: w().line ? 3 : undefined,
            }}
          >
            {w().word}
            <If when={!w().line && w().reading}>
              <Text
                class="text-primary"
                style={{fontSize: type.body, fontWeight: '400'}}
              >{`  ${w().reading}`}</Text>
            </If>
          </Text>
          <If when={!w().line && w().meaning}>
            <Text
              class="text-foreground"
              style={{
                fontSize: tv() ? type.title : type.body,
                numberOfLines: 2,
              }}
            >
              {w().meaning}
            </Text>
          </If>
          {quiet(w().line ? '' : w().sentence, type.caption, 2)}
          {quiet(w().line ? w().translation : '', type.body, 2)}
          {quiet(
            w().title && momentOf(w()),
            w().line ? type.caption : type.small,
            1,
          )}
          <If when={w().line}>
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
              }}
            >
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {tr("Save only, don't review")}
              </Text>
              <OnOff
                label={tr("Save only, don't review")}
                checked={w().reviewOff}
                onChange={off => (
                  Reviews.setReviewOff(w().key, off),
                  props.onChange()
                )}
              />
            </View>
          </If>
        </View>
        <View
          style={{
            flexDirection: 'row',
            alignSelf: under() ? 'flex-end' : undefined,
          }}
        >
          <If when={w().video}>
            <Button
              label={tr('Watch this moment')}
              icon="playCircle"
              iconOnly
              iconSize={tv() ? 22 : 18}
              variant="ghost"
              onPress={() => watchMoment(w().video, w().title, w().atMs)}
            />
          </If>
          <Button
            label={tr('Delete')}
            icon="trash"
            iconOnly
            iconSize={tv() ? 22 : 18}
            variant="ghost"
            onPress={felt(() => (Reviews.remove(w().key), props.onChange()))}
          />
        </View>
      </Pressable>
    </View>
  );
}

/** Send to Anki, Anki and CSV (`_sendToAnki`, `_export`): the words given
 * out, a pack feature but for the CSV, while the file is being made. */
function Exports(props: {empty: boolean}) {
  const working = signal(false);
  const locked = () => !learningState().unlocked;
  const run = async (
    make: () =>
      | Promise<string | number | undefined>
      | string
      | number
      | undefined,
    paid: boolean,
    done: (made: string | number) => string,
  ) => {
    if (props.empty || working()) return;
    if (paid && locked()) return showLocked();
    working.set(true);
    try {
      const made = await make();
      if (made !== undefined) say(done(made));
    } catch (e) {
      say(tr('Export failed: {0}', trFileMessage(e)));
    } finally {
      working.set(false);
      refreshLearning();
    }
  };
  const saved = (made: string | number) =>
    `${tr('Saved. In Anki, choose File › Import and pick this file.')}\n${made}`;
  const send = () =>
    void run(
      () => LearningExport.ankiSend([]),
      true,
      n => sentToAnki(Number(n)),
    );
  const anki = () =>
    void run(
      async () => saveExport(await LearningExport.ankiFile()),
      true,
      saved,
    );
  const csv = () =>
    void run(
      async () => saveExport(await LearningExport.csv()),
      false,
      path => `${tr('Vocabulary exported')}\n${path}`,
    );
  // A phone keeps the title: the exports fold into one menu.
  const narrow = () => windowSize().width < PHONE_BELOW;
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
      <Button
        label={tr('Send to Anki')}
        icon={locked() ? 'lock' : 'paperPlaneRight'}
        iconOnly={narrow()}
        iconSize={narrow() ? 20 : 18}
        variant="bar"
        busy={working()}
        onPress={send}
      />
      <If
        when={!narrow()}
        else={
          <Choice
            label={tr('Export')}
            icon="downloadSimple"
            iconSize={20}
            bare
            onBar
            items={[
              {value: 'anki', title: 'Anki'},
              {value: 'csv', title: 'CSV'},
            ]}
            value=""
            onChange={value => (value === 'anki' ? anki() : csv())}
          />
        }
      >
        <Button
          label="Anki"
          icon={locked() ? 'lock' : 'downloadSimple'}
          variant="bar"
          disabled={working()}
          onPress={anki}
        />
        <Button
          label="CSV"
          icon="downloadSimple"
          variant="bar"
          disabled={working()}
          onPress={csv}
        />
      </If>
    </View>
  );
}

/** One pill of the list's filters (`_LearningFilterPill`). */
function Filter(props: {label: string; on: boolean; onPick: () => void}) {
  return (
    <Button
      label={props.label}
      variant={props.on ? 'picked' : 'chip'}
      active={props.on}
      height={FILTER}
      onPress={() => {
        tick();
        props.onPick();
      }}
    />
  );
}

/** The page: the overview, then every word, searched and filtered by
 * language, video, and words or lines. */
export function VocabularyPage() {
  refreshReview();
  const book = signal(Reviews.book());
  const overview = signal(Reviews.overview(clockOffset()));
  const query = signal('');
  const language = signal<string | undefined>(undefined);
  const video = signal<string | undefined>(undefined);
  const lines = signal<boolean | undefined>(undefined);
  let list: ListRef | undefined;
  /** Where the words start under the overview. */
  let wordsAt = 0;
  const changed = () => {
    book.set(Reviews.book());
    overview.set(Reviews.overview(clockOffset()));
    refreshReview();
  };
  // A review opened from here changed the numbers: read again on the way back.
  const away = PageAway();
  let left = false;
  effect(() => {
    if (away()) left = true;
    else if (left) {
      left = false;
      untracked(changed);
    }
  });
  const shown = () => {
    const q = query().trim().toLowerCase();
    return book().filter(
      w =>
        (lines() === undefined || w.line === lines()) &&
        (language() === undefined || w.language === language()) &&
        (video() === undefined || w.video === video()) &&
        (!q ||
          [w.word, w.meaning, w.translation, w.reading].some(t =>
            t.toLowerCase().includes(q),
          )),
    );
  };
  /** Narrows the list to a language or a video of the overview, and shows
   * it (`_show`). */
  const narrow = (to: {language?: string; video?: string}) => {
    tick();
    language.set(to.language);
    video.set(to.video);
    list?.scrollTo({y: wordsAt, animated: true});
  };
  const languages = () => [...new Set(book().map(w => w.language))];
  const hasLines = () => book().some(w => w.line);
  const least = () => (tv() ? space.xxl : isPhone() ? space.lg : space.xl);
  const page = signal(0);
  const side = () => Math.max(least(), (page() - WIDEST) / 2);
  const filters = () => (
    <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
      <If when={video()}>
        {picked => (
          <Button
            label={book().find(w => w.video === picked())?.title ?? ''}
            icon="playCircle"
            iconTone="primary"
            iconSize={16}
            variant="chip"
            height={FILTER}
            end={tone => <Icon name="x" size={16} tone={tone} />}
            onPress={() => video.set(undefined)}
          />
        )}
      </If>
      <If when={hasLines()}>
        <Each of={[undefined, false, true]}>
          {only => (
            <Filter
              label={
                only() === undefined
                  ? tr('All')
                  : only()
                    ? tr('Lines')
                    : tr('Words')
              }
              on={lines() === only()}
              onPick={() => lines.set(only())}
            />
          )}
        </Each>
      </If>
      <If when={languages().length > 1}>
        <Each of={[undefined, ...languages()]}>
          {code => (
            <Filter
              label={code() ? bookLanguage(code() ?? '') : tr('All')}
              on={language() === code()}
              onPick={() => (language.set(code()), video.set(undefined))}
            />
          )}
        </Each>
      </If>
    </View>
  );
  const header = () => (
    <View
      style={{gap: space.xl, paddingTop: space.lg, paddingBottom: space.md}}
    >
      <VocabularyOverview
        overview={overview()}
        wide={
          !tv() && page() - 2 * side() >= PAIRS_FROM && textGrowth() <= 1.35
        }
        onLanguage={code => narrow({language: code})}
        onVideo={id => narrow({video: id})}
      />
      <View onLayout={e => (wordsAt = e.bounds.origin.y - space.md)}>
        <Panel pad={tv() ? space.xl : space.lg}>
          <View
            style={{
              flexDirection: isPhone() ? 'column' : 'row',
              alignItems: isPhone() ? 'stretch' : 'center',
              justifyContent: 'space-between',
              gap: space.sm,
            }}
          >
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.sm,
              }}
            >
              <Text
                role="header"
                class="text-foreground"
                style={{
                  fontSize: tv() ? type.titleLarge : type.title,
                  fontWeight: '700',
                }}
              >
                {tr('All words')}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {tr('{0} words', shown().length)}
              </Text>
            </View>
            <View
              style={{
                width: isPhone() ? '100%' : tv() ? SEARCH.tv : SEARCH.width,
              }}
            >
              <SearchField
                value={query()}
                placeholder={tr('Search words')}
                iconSize={18}
                onChange={t => query.set(t)}
              />
            </View>
          </View>
          <If
            when={video() !== undefined || hasLines() || languages().length > 1}
          >
            {filters()}
          </If>
        </Panel>
      </View>
    </View>
  );
  return (
    <View style={{flex: 1}} onLayout={e => page.set(e.bounds.size.width)}>
      <PageBar
        title={tr('Vocabulary book')}
        trailing={<Exports empty={book().length === 0} />}
      />
      <If
        when={book().length > 0}
        else={
          <Notice
            icon="bookOpenText"
            title={tr('No words yet')}
            detail={tr(
              'Tap a word in the subtitles, then Add to vocabulary book: it keeps the line and the moment.',
            )}
          />
        }
      >
        <List
          smoothWheel={smoothWheel()}
          ref={(view: ListRef) => (list = view)}
          each={shown()}
          keyExtractor={w => w.key}
          estimatedItemSize={ROW_ESTIMATE}
          header={header()}
          style={{flex: 1}}
          contentStyle={{paddingHorizontal: side(), paddingBottom: 48}}
          footer={
            <If when={shown().length === 0}>
              <Panel pad={space.xxl}>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.body, textAlign: 'center'}}
                >
                  {tr('No matching words')}
                </Text>
              </Panel>
            </If>
          }
        >
          {w => (
            <View style={{paddingBottom: tv() ? space.md : space.sm}}>
              <WordRow card={w()} onChange={changed} />
            </View>
          )}
        </List>
      </If>
    </View>
  );
}
