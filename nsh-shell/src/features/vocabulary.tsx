import {Image, List, signal, Text, View, windowSize} from 'nsh';
import {
  type BookCard,
  type BookOverview,
  LearningExport,
  Reviews,
} from 'lumtub-native';
import {language as interfaceLanguage, tr, trFileMessage} from '../app/l10n';
import {showLocked} from '../app/learning-buy';
import {learningState, refreshLearning} from '../app/learning';
import {say} from '../app/say';
import {
  clockOffset,
  refreshReview,
  reviewToday,
  watchMoment,
} from '../app/learning-study';
import {navigate} from '../app/nav';
import {atLeast, PHONE_BELOW} from '../app/form';
import {
  Button,
  Chips,
  Choice,
  display,
  Icon,
  inkOf,
  Meter,
  Notice,
  OnOff,
  PageBar,
  Panel,
  SearchField,
  space,
  Tap,
  type,
} from '../ui';
import {packName} from './learning-settings';
import {clock} from './review';
import {felt} from '../app/haptics';

/** About how tall a word is before it is measured, in points: a list
 * takes an unmeasured row for 50 and builds too many of them. */
const ROW_ESTIMATE = 72;

/** The weeks the heat map shows. */
const WEEKS = 26;

/** A language's name for the book; its code when no dictionary has it. */
const bookLanguage = (code: string) =>
  packName(code) === code ? code.toUpperCase() : packName(code);

/** A video's picture, 16:9, [width] points across. */
function VideoPicture(props: {video: string; width: number}) {
  return (
    <View
      class="bg-raised rounded-(--radius-lg)"
      style={{
        width: props.width,
        height: (props.width * 9) / 16,
        overflow: 'hidden',
      }}
    >
      <Image
        src={`https://i.ytimg.com/vi/${props.video}/mqdefault.jpg`}
        accessible={false}
        style={{width: '100%', height: '100%', objectFit: 'cover'}}
      />
    </View>
  );
}

/** Today's review: how much is left and how long it takes, a bar of done
 * against left, the videos today's words were heard in, and the button
 * (`_TodayCard`). */
function TodayCard() {
  const today = reviewToday;
  const left = () => today().queue.length;
  const total = () => today().reviewed + left();
  const scenes = () => {
    const by = new Map<string, {title: string; words: number}>();
    for (const card of today().queue) {
      if (!card.video) continue;
      const scene = by.get(card.video) ?? {title: card.title, words: 0};
      scene.words += 1;
      by.set(card.video, scene);
    }
    return [...by.entries()].slice(0, 3);
  };
  return (
    <Panel
      title={tr("Today's review")}
      trailing={
        <If when={today().streak > 0}>
          <Text
            style={{
              color: inkOf('hard'),
              fontSize: type.caption,
              fontWeight: '600',
            }}
          >
            {tr('{0} days in a row', today().streak)}
          </Text>
        </If>
      }
    >
      <View
        style={{flexDirection: 'row', alignItems: 'flex-end', gap: space.sm}}
      >
        <Text
          class="text-foreground"
          style={{fontSize: display.md, fontWeight: '700'}}
        >
          {left() === 0 ? tr('All done for today') : tr('{0} left', left())}
        </Text>
        <If when={left() > 0}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.body, paddingBottom: space.xs}}
          >
            {tr('About {0} min', today().minutes)}
          </Text>
        </If>
      </View>
      <View style={{gap: space.xs}}>
        <View style={{flexDirection: 'row', justifyContent: 'space-between'}}>
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr('Reviewed today')}
          </Text>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption}}
          >{`${today().reviewed} / ${total()}`}</Text>
        </View>
        <Meter
          value={total() === 0 ? 1 : today().reviewed / total()}
          height={8}
        />
      </View>
      <If when={scenes().length > 0}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, fontWeight: '600'}}
        >
          {tr("Today's words come from")}
        </Text>
        <View style={{flexDirection: 'row', gap: space.md}}>
          <Each of={scenes()}>
            {scene => (
              <View style={{flex: 1, gap: space.xs}}>
                <VideoPicture video={scene()[0]} width={150} />
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {tr('{0} words', scene()[1].words)}
                </Text>
                <Text
                  class="text-foreground"
                  style={{fontSize: type.caption, numberOfLines: 1}}
                >
                  {scene()[1].title}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </If>
      <Button
        label={left() === 0 ? tr('Open') : tr('Start review')}
        icon={learningState().unlocked ? 'playCircle' : 'lock'}
        variant="primary"
        onPress={() => navigate({name: 'review'})}
      />
    </Panel>
  );
}

/** Where each language's words stand: new, being learnt, learnt, as one
 * bar of three parts, each also written out below (`_StatesCard`). */
function StatesCard(props: {
  overview: BookOverview;
  onLanguage: (language: string) => void;
}) {
  const names = [tr('New words'), tr('Being learnt'), tr('Learnt')];
  const parts = (d: BookOverview['decks'][number]) => [
    d.fresh,
    d.learning,
    d.known,
  ];
  const totals = () =>
    [0, 1, 2].map(i =>
      props.overview.decks.reduce((sum, d) => sum + parts(d)[i], 0),
    );
  const shade = (i: number) =>
    i === 0 ? 'bg-muted' : i === 2 ? 'bg-primary' : undefined;
  const learning = (i: number) => (i === 1 ? inkOf('learning') : undefined);
  return (
    <Panel title={tr('Word states')}>
      <Each of={props.overview.decks}>
        {deck => (
          <Tap
            label={`${bookLanguage(deck().language)}, ${parts(deck())
              .map((n, i) => `${names[i]} ${n}`)
              .join(', ')}`}
            onPress={() => props.onLanguage(deck().language)}
          >
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.xs,
              }}
            >
              <Text
                class="text-foreground"
                style={{
                  flex: 1,
                  fontSize: type.body,
                  fontWeight: '600',
                  numberOfLines: 1,
                }}
              >
                {bookLanguage(deck().language)}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {tr('{0} words', deck().fresh + deck().learning + deck().known)}
              </Text>
              <Icon name="caretRight" size={14} tone="muted-foreground" />
            </View>
            <View
              style={{
                flexDirection: 'row',
                height: 10,
                borderRadius: 5,
                overflow: 'hidden',
              }}
            >
              <Each of={parts(deck())}>
                {(n, i) => (
                  <If when={n() > 0}>
                    <View
                      class={shade(i())}
                      style={{flex: n(), backgroundColor: learning(i())}}
                    />
                  </If>
                )}
              </Each>
            </View>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {parts(deck())
                .map((n, i) => `${names[i]} ${n}`)
                .join('  ·  ')}
            </Text>
          </Tap>
        )}
      </Each>
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.xl}}>
        <Each of={totals()}>
          {(n, i) => (
            <View style={{gap: 2}}>
              <Text
                class="text-foreground"
                style={{fontSize: type.heading, fontWeight: '700'}}
              >
                {String(n())}
              </Text>
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.xs,
                }}
              >
                <View
                  class={shade(i())}
                  style={{
                    width: 8,
                    height: 8,
                    borderRadius: 4,
                    backgroundColor: learning(i()),
                  }}
                />
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {names[i()]}
                </Text>
              </View>
            </View>
          )}
        </Each>
      </View>
    </Panel>
  );
}

/** The narrow weekday names, Sunday first. */
const WEEKDAYS = () =>
  interfaceLanguage().startsWith('zh')
    ? ['日', '一', '二', '三', '四', '五', '六']
    : ['S', 'M', 'T', 'W', 'T', 'F', 'S'];

/** The last seven days as bars. */
function Bars(props: {counts: number[]}) {
  const most = () => Math.max(0, ...props.counts);
  const day = (i: number) => (new Date().getDay() - (6 - i) + 7) % 7;
  return (
    <View style={{flexDirection: 'row', height: 176, gap: space.sm}}>
      <Each of={props.counts}>
        {(n, i) => (
          <View
            accessibilityLabel={`${WEEKDAYS()[day(i())]} ${n()}`}
            style={{flex: 1, alignItems: 'center', gap: space.xs}}
          >
            <Text
              class={i() === 6 ? 'text-primary' : 'text-muted-foreground'}
              style={{fontSize: type.caption - 1, minHeight: 14}}
            >
              {n() > 0 ? String(n()) : ''}
            </Text>
            <View
              style={{
                flex: 1,
                width: '100%',
                maxWidth: 40,
                justifyContent: 'flex-end',
              }}
            >
              <View
                class="bg-primary"
                style={{
                  height: `${most() === 0 ? 4 : Math.max(4, (n() / most()) * 100)}%`,
                  borderTopLeftRadius: 8,
                  borderTopRightRadius: 8,
                  opacity: i() === 6 ? 1 : 0.4,
                }}
              />
            </View>
            <Text
              class={i() === 6 ? 'text-primary' : 'text-muted-foreground'}
              style={{
                fontSize: type.caption - 1,
                fontWeight: i() === 6 ? '700' : '400',
              }}
            >
              {WEEKDAYS()[day(i())]}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** Half a year of days as squares, a column a week, Monday on top, the
 * last column holding today. */
function Heat(props: {counts: number[]}) {
  const weekday = (new Date().getDay() + 6) % 7;
  const cells = () => props.counts.slice(-(7 * (WEEKS - 1) + weekday + 1));
  const total = () => cells().reduce((a, b) => a + b, 0);
  const most = () => Math.max(0, ...cells());
  const columns = () => {
    const out: number[][] = [];
    for (let i = 0; i < cells().length; i += 7)
      out.push(cells().slice(i, i + 7));
    return out;
  };
  const alpha = (n: number) =>
    n === 0 || most() === 0
      ? 0
      : [0.3, 0.5, 0.75, 1][
          Math.min(4, Math.max(1, Math.ceil((n * 4) / most()))) - 1
        ];
  return (
    <View
      accessibilityLabel={tr('Past six months · {0} reviews', total())}
      style={{gap: space.sm, height: 176}}
    >
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('Past six months · {0} reviews', total())}
      </Text>
      <View style={{flexDirection: 'row', gap: 3}}>
        <Each of={columns()}>
          {column => (
            <View style={{gap: 3}}>
              <Each of={column()}>
                {n => (
                  <View
                    class={alpha(n()) === 0 ? 'bg-muted' : 'bg-primary'}
                    style={{
                      width: 14,
                      height: 14,
                      borderRadius: 4,
                      opacity: alpha(n()) === 0 ? 1 : alpha(n()),
                    }}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

/** Reviews by day: the last seven days as bars, or half a year as squares,
 * with this week against the last below (`_ActivityCard`). */
function ActivityCard(props: {overview: BookOverview}) {
  const months = signal(false);
  const sum = (from: number, to: number) =>
    props.overview.activity.slice(from, to).reduce((a, b) => a + b, 0);
  const all = () => props.overview.activity;
  const thisWeek = () => sum(all().length - 7, all().length);
  const lastWeek = () => sum(all().length - 14, all().length - 7);
  const change = () =>
    lastWeek() === 0
      ? undefined
      : Math.round(((thisWeek() - lastWeek()) * 100) / lastWeek());
  const stat = (value: string, label: string) => (
    <View style={{gap: 2}}>
      <Text
        class="text-foreground"
        style={{fontSize: type.heading, fontWeight: '700'}}
      >
        {value}
      </Text>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {label}
      </Text>
    </View>
  );
  return (
    <Panel
      title={tr('Study activity')}
      trailing={
        <Chips
          items={[false, true]}
          label={m => (m ? tr('Six months') : tr('Last 7 days'))}
          selected={m => months() === m}
          onPick={m => months.set(m)}
        />
      }
    >
      <If when={months()} else={<Bars counts={all().slice(-7)} />}>
        <Heat counts={all()} />
      </If>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'flex-end',
          gap: space.xxl,
        }}
      >
        {stat(String(thisWeek()), tr('Reviewed this week'))}
        {stat(
          (thisWeek() / 7).toFixed(thisWeek() % 7 === 0 ? 0 : 1),
          tr('Daily average'),
        )}
        <If when={change() !== undefined}>
          <Text
            class="text-primary"
            style={{fontSize: type.caption, fontWeight: '600'}}
          >
            {tr(
              'vs last week {0}',
              `${(change() ?? 0) > 0 ? '+' : ''}${change()}%`,
            )}
          </Text>
        </If>
      </View>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {tr('About {0} s per word', Math.round(props.overview.secondsPerWord))}
      </Text>
    </Panel>
  );
}

/** The videos most words were saved from; pressing one shows its words
 * (`_SourcesCard`). */
function SourcesCard(props: {
  overview: BookOverview;
  onVideo: (video: string) => void;
}) {
  const most = () => Math.max(1, ...props.overview.sources.map(s => s.words));
  return (
    <Panel title={tr('Where your words come from')}>
      <If when={props.overview.sources.length === 0}>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr("Tap a word in a video's subtitles to save it.")}
        </Text>
      </If>
      <Each of={props.overview.sources}>
        {source => (
          <Tap
            label={`${source().title || source().video}, ${tr('{0} words', source().words)}`}
            onPress={() => props.onVideo(source().video)}
          >
            <View
              style={{
                flexDirection: 'row',
                alignItems: 'center',
                gap: space.md,
              }}
            >
              <VideoPicture video={source().video} width={112} />
              <View style={{flex: 1, gap: space.xs}}>
                <Text
                  class="text-foreground"
                  style={{
                    fontSize: type.body,
                    fontWeight: '600',
                    numberOfLines: 2,
                  }}
                >
                  {source().title || source().video}
                </Text>
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.sm,
                  }}
                >
                  <View style={{flex: 1}}>
                    <Meter value={source().words / most()} height={4} />
                  </View>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.caption}}
                  >
                    {tr('{0} words', source().words)}
                  </Text>
                </View>
              </View>
            </View>
          </Tap>
        )}
      </Each>
    </Panel>
  );
}

/** A word or saved line of the book, with what can be done with it. */
function WordRow(props: {card: BookCard; onChange: () => void}) {
  const w = () => props.card;
  return (
    <Panel>
      <View
        style={{flexDirection: 'row', alignItems: 'flex-start', gap: space.sm}}
      >
        <View style={{flex: 1, gap: space.xs}}>
          <Text
            class="text-foreground"
            style={{
              fontSize: w().line ? type.title : type.title,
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
          <If when={w().meaning}>
            <Text
              class="text-foreground"
              style={{fontSize: type.body, numberOfLines: 2}}
            >
              {w().meaning}
            </Text>
          </If>
          <If when={!w().line && w().sentence}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, numberOfLines: 2}}
            >
              {w().sentence}
            </Text>
          </If>
          <If when={w().line && w().translation}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.body, numberOfLines: 2}}
            >
              {w().translation}
            </Text>
          </If>
          <If when={w().title}>
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, numberOfLines: 1}}
            >{`${w().title} · ${clock(w().atMs)}`}</Text>
          </If>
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
        <If when={w().video}>
          <Button
            label={tr('Watch this moment')}
            icon="playCircle"
            iconOnly
            variant="ghost"
            onPress={() => watchMoment(w().video, w().title, w().atMs)}
          />
        </If>
        <Button
          label={tr('Delete')}
          icon="trash"
          iconOnly
          variant="ghost"
          onPress={felt(() => (Reviews.remove(w().key), props.onChange()))}
        />
      </View>
    </Panel>
  );
}

/** Send to Anki, Anki and CSV (`_sendToAnki`, `_export`): the words given
 * out, a pack feature but for the CSV, while the file is being made. */
function Exports(props: {empty: boolean}) {
  const working = signal(false);
  const locked = () => !learningState().unlocked;
  const run = async (
    make: () => Promise<string | number> | string | number,
    paid: boolean,
    done: (made: string | number) => string,
  ) => {
    if (props.empty || working()) return;
    if (paid && locked()) return showLocked();
    working.set(true);
    try {
      say(done(await make()));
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
      n =>
        n === 0
          ? tr('Nothing new: these words are in the Lumtub deck already')
          : tr('{0} words added to the Lumtub deck in Anki', n),
    );
  const anki = () => void run(() => LearningExport.ankiFile(), true, saved);
  const csv = () =>
    void run(
      () => LearningExport.csv(),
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
        variant="ghost"
        busy={working()}
        onPress={send}
      />
      <If
        when={!narrow()}
        else={
          <Choice
            label={tr('Export')}
            icon="downloadSimple"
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
          variant="ghost"
          disabled={working()}
          onPress={anki}
        />
        <Button
          label="CSV"
          icon="downloadSimple"
          variant="ghost"
          disabled={working()}
          onPress={csv}
        />
      </If>
    </View>
  );
}

/** The word book (`_VocabularyPage`): the overview of today's review, the words'
 * states, the days studied and where the words come from, above every
 * word, searched and filtered by language, video, and words or lines. */
export function VocabularyPage() {
  const book = signal(Reviews.book());
  const overview = signal(Reviews.overview(clockOffset()));
  const query = signal('');
  const language = signal<string | undefined>(undefined);
  const video = signal<string | undefined>(undefined);
  const lines = signal<boolean | undefined>(undefined);
  const changed = () => {
    book.set(Reviews.book());
    overview.set(Reviews.overview(clockOffset()));
    refreshReview();
  };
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
  const languages = () => [...new Set(book().map(w => w.language))];
  const hasLines = () => book().some(w => w.line);
  const header = () => (
    <View style={{gap: space.lg, paddingBottom: space.lg}}>
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.lg}}>
        <View style={{flex: 3, minWidth: atLeast(320)}}>
          <TodayCard />
        </View>
        <View style={{flex: 2, minWidth: atLeast(280)}}>
          <StatesCard
            overview={overview()}
            onLanguage={l => (language.set(l), video.set(undefined))}
          />
        </View>
      </View>
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.lg}}>
        <View style={{flex: 3, minWidth: atLeast(320)}}>
          <ActivityCard overview={overview()} />
        </View>
        <View style={{flex: 2, minWidth: atLeast(280)}}>
          <SourcesCard
            overview={overview()}
            onVideo={v => (video.set(v), language.set(undefined))}
          />
        </View>
      </View>
      <Panel
        title={tr('All words')}
        trailing={
          <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
            {tr('{0} words', shown().length)}
          </Text>
        }
      >
        <SearchField
          value={query()}
          placeholder={tr('Search words')}
          onChange={t => query.set(t)}
        />
        <If
          when={video() !== undefined || hasLines() || languages().length > 1}
        >
          <View style={{gap: space.sm}}>
            <If when={video() !== undefined}>
              <Chips
                items={[true]}
                label={() => book().find(w => w.video === video())?.title ?? ''}
                selected={() => true}
                icon={() => 'playCircle'}
                onPick={() => video.set(undefined)}
              />
            </If>
            <If when={hasLines()}>
              <Chips
                items={[undefined, false, true]}
                label={l =>
                  l === undefined ? tr('All') : l ? tr('Lines') : tr('Words')
                }
                selected={l => lines() === l}
                onPick={l => lines.set(l)}
              />
            </If>
            <If when={languages().length > 1}>
              <Chips
                items={[undefined, ...languages()]}
                label={l => (l === undefined ? tr('All') : bookLanguage(l))}
                selected={l => language() === l}
                onPick={l => (language.set(l), video.set(undefined))}
              />
            </If>
          </View>
        </If>
      </Panel>
    </View>
  );
  return (
    <View style={{flex: 1}}>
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
              'No words yet. Tap a word in a subtitle and choose Add to vocabulary book.',
            )}
          />
        }
      >
        <List
          each={shown()}
          keyExtractor={w => w.key}
          estimatedItemSize={ROW_ESTIMATE}
          header={header()}
          style={{flex: 1}}
          contentClass="px-6 pb-6"
          footer={
            <If when={shown().length === 0}>
              <Text
                class="text-muted-foreground"
                style={{textAlign: 'center', padding: space.xl}}
              >
                {tr('No matching words')}
              </Text>
            </If>
          }
        >
          {w => (
            <View style={{paddingBottom: space.sm}}>
              <WordRow card={w()} onChange={changed} />
            </View>
          )}
        </List>
      </If>
    </View>
  );
}
