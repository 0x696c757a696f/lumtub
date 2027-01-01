import {
  computed,
  cleanup,
  Clipboard,
  effect,
  fontScale,
  List,
  type ListRef,
  resource,
  signal,
  Text,
  token,
  View,
} from 'nsh';
import {saveExport} from '../app/save-export';
import {
  Church,
  type Playable,
  type SubtitleLine,
  SubtitleList,
  Summary,
  WordCards,
  type WordView,
} from 'lumtub-native';
import {clockAt} from '../app/clock';
import {touchFirst} from '../app/form';
import {learningState} from '../app/learning';
import {beside, linePlayer} from '../app/line-player';
import {navigate, playing} from '../app/nav';
import {say} from '../app/say';
import {subtitlesGrown} from '../app/speech';
import {tr, trMessage, trFileMessage} from '../app/l10n';
import {translateForeign, translateTarget} from '../app/translation';
import {tv} from '../app/tv';
import {
  chineseAsOne,
  learningMode,
  SUBTITLE_LIST_MODES,
  type SubtitleListMode,
  subtitleListMode,
  useSubtitleListMode,
} from '../app/preferences';
import {
  smoothWheel,
  Button,
  Choice,
  control,
  fingers,
  LineMenu,
  LineMenuItem,
  MenuSeparator,
  Notice,
  onPage,
  Pressable,
  rests,
  RubyLine,
  SearchField,
  space,
  SkeletonRows,
  StateChip,
  tint,
  tip,
  type,
} from '../ui';
import {explainLine} from './line-explanation';
import {PlayerPanel} from './panel-parts';
import {SpeechOffer} from './speech-offer';
import {noteDraft} from './video-notes';
import {openWord} from './word-card';
import {felt} from '../app/haptics';

/** The list's width beside the picture (`showSubtitleList`). */
const WIDTH = 430;
/** Searching thousands of lines waits for this pause in typing, in ms. */
const TYPING_PAUSE = 250;
/** Where the playing line is kept: a third of the way down. */
const READING_PLACE = 0.3;
/** The room under the last line, for the button over the list. */
const LIST_FOOT = 64;
/** How far a finger moves before the list counts as dragged, in points. */
const DRAG = 8;

/** The icons beside the search box. */
const headIcon = () => (tv() ? 22 : 20);

/** Read by whole sentence: kept while the app runs (`_readBySentence`). */
const bySentence = signal(false);

/** What the list reads: the video's subtitles by their places in
 * `Playable.subtitles`, -1 for none. */
export interface SubtitleListSource {
  id: string;
  source: number;
  first: number;
  second: number;
}

/** A line with exactly one new word among at least three: the easiest line
 * to learn something from (`oneNew`). */
function oneNew(pieces: WordView[]): boolean {
  const words = pieces.filter(w => w.isWord);
  return words.length >= 3 && words.filter(w => w.unknown).length === 1;
}

/** The index of the line playing at [position], or -1 before the first
 * (`cueIndexAt`): the last line starting at or before it. */
function lineAt(lines: SubtitleLine[], position: number): number {
  let low = 0;
  let high = lines.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (lines[middle].start > position) high = middle;
    else low = middle + 1;
  }
  return low - 1;
}

/** The subtitle list (lib/ui/subtitle_list_panel.dart): every line of the subtitle
 * shown with the second subtitle's words under it, the playing line marked
 * and kept in view; a press jumps there. Searching marks the lines that
 * match and steps between them; the lines can be read as whole sentences
 * and saved as CSV. It fills the room it is given. */
export function SubtitleLines(props: {
  of: SubtitleListSource;
  position: number;
  onSeek: (seconds: number) => void;
  onClose: () => void;
  /** Set for a video without subtitles, to offer speech recognition in place of the
   * list; [onDone] gets the place of the subtitle made. */
  offer?: {playable: Playable; onDone: (index: number) => void};
  /** What the system covers of the list's end. */
  foot?: number;
}) {
  const lines = resource(
    () =>
      [
        props.of.source,
        props.of.first,
        props.of.second,
        subtitleListMode(),
        bySentence(),
        subtitlesGrown(),
      ] as const,
    async ([source, first, second, mode, sentences]) =>
      SubtitleList.lines(source, first, second, mode, sentences),
  );
  const wholes = new Map<string, Promise<string>>();
  const typed = signal('');
  const query = signal('');
  let typing: ReturnType<typeof setTimeout> | undefined;
  const onType = (text: string) => {
    typed.set(text);
    if (typing) clearTimeout(typing);
    typing = setTimeout(
      () => (query.set(text.trim().toLowerCase()), match.set(-1)),
      TYPING_PAUSE,
    );
  };
  cleanup(() => typing && clearTimeout(typing));
  /** Which match was stepped to last, for the arrows. */
  const match = signal(-1);
  /** Following the playing line stops while the person scrolls. */
  const follow = signal(true);
  /** Where a finger went down on the list: only a drag stops following. */
  let touched = 0;
  let list: ListRef | undefined;

  /** A listen without subtitles is on, so they cannot be read here either
   * (`StudyVeil`). */
  const veiled = () => linePlayer()?.hidden() ?? false;

  const all = () => lines() ?? [];
  /** The lines shown, those that match the search, each with its place. A row
   * reads its line here and not in `all()`: when the lines are replaced by
   * fewer, a row about to go is asked once more. */
  const shown = computed(() => {
    const q = query();
    const rows = all().map((line, at) => ({line, at}));
    return q
      ? rows.filter(
          ({line}) =>
            line.text.toLowerCase().includes(q) ||
            (line.second ?? '').toLowerCase().includes(q),
        )
      : rows;
  });
  /** Where line [at] stands among the lines shown; -1 when it is not. */
  const shownAt = (at: number) =>
    query() ? shown().findIndex(entry => entry.at === at) : at;
  const current = computed(() => lineAt(all(), props.position));
  effect(() => {
    const at = shownAt(current());
    if (follow() && !query() && at >= 0)
      list?.scrollToIndex({
        index: at,
        animated: true,
        viewPosition: READING_PLACE,
      });
  });
  const both = () =>
    (props.of.first >= 0 && props.of.second >= 0) ||
    SubtitleList.withOriginal(props.of.source, props.of.first, props.of.second);

  function step(by: number) {
    const rows = shown();
    if (rows.length === 0) return;
    const at = shownAt(current());
    const from = at >= 0 ? at : match();
    const next =
      from < 0
        ? by > 0
          ? 0
          : rows.length - 1
        : (from + by + rows.length) % rows.length;
    match.set(next);
    props.onSeek(rows[next].line.start);
    list?.scrollToIndex({
      index: next,
      animated: true,
      viewPosition: READING_PLACE,
    });
  }
  function copy(line?: SubtitleLine) {
    if (!line) return;
    void Clipboard.writeText(
      [line.text, line.second].filter(t => t).join('\n'),
    ).then(() => say(tr('Subtitle copied')));
  }
  const videoTitle = () => {
    const now = playing();
    return now && 'video' in now ? now.video.title : '';
  };
  /** Has line [i], or the [part] of it selected, explained. */
  function explain(i: number, part?: string) {
    const line = all().at(i);
    if (!line) return;
    explainLine({
      text: part ?? line.text,
      title: videoTitle(),
      around: [...(part ? [line.text] : []), ...beside(all(), i)],
      video: props.of.id,
      at: line.start,
    });
  }
  /** A note on line [i], as the subtitles' words and the second line, or
   * on the [part] of it selected. */
  function note(i: number, part?: string) {
    const line = all().at(i);
    if (!line) return;
    noteDraft.set({
      video: props.of.id,
      title: videoTitle(),
      at: line.start,
      quote: part ?? [line.text, line.second].filter(t => t).join('\n'),
      before: all()
        .slice(Math.max(0, i - 3), part ? i + 1 : i)
        .map(l => l.text),
      after: all()
        .slice(i + 1, i + 4)
        .map(l => l.text),
      onDone: () => undefined,
    });
  }
  /** The line the menu is for, which may be gone by the time something in the
   * menu is chosen, and what is selected in the list. */
  let pointed = 0;
  const part = signal('');
  const menu = () => (
    <>
      <If when={part()}>
        <If when={Summary.can()}>
          <LineMenuItem
            icon="lightbulb"
            label={tr('Explain the selection with AI')}
            onSelect={() => explain(pointed, part())}
          />
        </If>
        <LineMenuItem
          icon="notePencil"
          label={tr('Save the selection as a note')}
          onSelect={() => note(pointed, part())}
        />
        <MenuSeparator />
      </If>
      <LineMenuItem
        icon="copy"
        label={tr('Copy')}
        onSelect={() => copy(all().at(pointed))}
      />
      <If when={Summary.can()}>
        <LineMenuItem
          icon="lightbulb"
          label={tr('Explain with AI')}
          onSelect={() => explain(pointed)}
        />
      </If>
      <LineMenuItem
        icon="notePencil"
        label={tr('Save as note')}
        onSelect={() => note(pointed)}
      />
    </>
  );
  async function exportCsv() {
    try {
      const made = await SubtitleList.export(
        props.of.source,
        props.of.first,
        props.of.second,
        subtitleListMode(),
        bySentence(),
        props.of.id,
      );
      const path = await saveExport(made);
      if (path) say(tr('Saved to {0}', path));
    } catch (e) {
      say(tr('Export failed: {0}', trFileMessage(e)));
    }
  }

  const header = (
    <View
      style={{
        paddingHorizontal: space.md,
        paddingBottom: space.sm,
        gap: space.xs,
      }}
    >
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <View style={{flex: 1, marginEnd: space.xs}}>
          <SearchField
            value={typed()}
            placeholder={tr('Search subtitles')}
            onChange={onType}
          />
        </View>
        <Button
          label={
            bySentence()
              ? tr('Show line by line')
              : tr('Read by whole sentence, translated as a whole')
          }
          icon="bookOpenText"
          iconOnly
          iconSize={headIcon()}
          variant="ghost"
          active={bySentence()}
          onPress={felt(() => (bySentence.set(!bySentence()), match.set(-1)))}
        />
        <If when={both()}>
          <Choice
            label={tr('List shows')}
            icon="rows"
            iconSize={24}
            bare
            items={SUBTITLE_LIST_MODES.map(m => ({
              value: m.id,
              title: tr(m.name),
            }))}
            value={subtitleListMode()}
            onChange={v => useSubtitleListMode(v as SubtitleListMode)}
          />
        </If>
        <Button
          label={tr('Export as CSV')}
          icon="downloadSimple"
          iconOnly
          iconSize={headIcon()}
          variant="ghost"
          onPress={() => void exportCsv()}
        />
      </View>
      <If when={query()}>
        <View style={{flexDirection: 'row', alignItems: 'center'}}>
          <Text
            class="text-muted-foreground"
            style={{
              fontSize: type.caption,
              fontVariant: ['tabular-nums'],
              flex: 1,
            }}
          >
            {shown().length === 0 ? '0' : `${match() + 1}/${shown().length}`}
          </Text>
          <Button
            label={tr('Previous match')}
            icon="caretUp"
            iconOnly
            variant="ghost"
            size="sm"
            onPress={felt(() => step(-1))}
          />
          <Button
            label={tr('Next match')}
            icon="caretDown"
            iconOnly
            variant="ghost"
            size="sm"
            onPress={felt(() => step(1))}
          />
        </View>
      </If>
    </View>
  );

  return (
    <View style={{flex: 1}}>
      {header}
      <View class="border-t border-border" style={{flex: 1}}>
        <If
          when={!lines.loading() || all().length > 0}
          else={
            <View style={{flex: 1, paddingHorizontal: space.lg}}>
              <SkeletonRows rows={6} />
            </View>
          }
        >
          <If
            when={all().length > 0}
            else={
              <If
                when={props.offer}
                else={
                  <Notice
                    icon="subtitles"
                    title={
                      lines.error()
                        ? trMessage(lines.error())
                        : props.of.first < 0 && props.of.second < 0
                          ? tr('Turn on a subtitle first')
                          : tr("This subtitle can't be listed")
                    }
                  />
                }
              >
                {offer => (
                  <SpeechOffer
                    id={props.of.id}
                    playable={offer().playable}
                    onDone={offer().onDone}
                    onSetUp={() => (
                      props.onClose(),
                      navigate({name: 'settings', category: 'subtitles'})
                    )}
                  />
                )}
              </If>
            }
          >
            {/* With a mouse words are picked out of the lines, and the menu
                then offers to explain or keep just those. */}
            <View
              selectable={!touchFirst}
              onSelectionChange={e => part.set(e.text.trim())}
              class={veiled() ? 'blur-sm' : ''}
              style={{flex: 1, pointerEvents: veiled() ? 'none' : 'auto'}}
            >
              <LineMenu items={menu}>
                <List
                  smoothWheel={smoothWheel()}
                  ref={(r: ListRef) => (list = r)}
                  each={shown()}
                  keyExtractor={entry => String(entry.at)}
                  style={{flex: 1}}
                  contentStyle={{
                    paddingTop: space.xs,
                    paddingBottom: LIST_FOOT + (props.foot ?? 0),
                  }}
                  onWheel={() => follow.set(false)}
                  onTouchStart={e => (touched = e.pageY)}
                  onTouchMove={e => {
                    if (Math.abs(e.pageY - touched) > DRAG) follow.set(false);
                  }}
                >
                  {entry => (
                    <Line
                      line={entry().line}
                      query={query()}
                      playing={entry().at === current()}
                      whole={
                        bySentence() &&
                        !(
                          subtitleListMode() === 'secondOver' &&
                          entry().line.second
                        )
                          ? wholes
                          : undefined
                      }
                      onPointed={() => (pointed = entry().at)}
                      onPress={() => (
                        follow.set(true),
                        props.onSeek(entry().line.start)
                      )}
                      onCopy={() => copy(entry().line)}
                    />
                  )}
                </List>
              </LineMenu>
            </View>
            <If when={!follow()}>
              <View
                style={{
                  position: 'absolute',
                  left: 0,
                  right: 0,
                  bottom: space.md + (props.foot ?? 0),
                  alignItems: 'center',
                }}
              >
                <Button
                  label={tr('Back to the current line')}
                  icon="crosshair"
                  variant="tonal"
                  onPress={felt(() => follow.set(true))}
                />
              </View>
            </If>
          </If>
        </If>
      </View>
    </View>
  );
}

/** The subtitle list over the player (`showSubtitleList`). */
export function SubtitleListPanel(
  props: Parameters<typeof SubtitleLines>[0] & {onClose: () => void},
) {
  return (
    <PlayerPanel
      title={tr('Subtitle list')}
      width={tv() ? 500 : WIDTH}
      onClose={props.onClose}
    >
      <SubtitleLines {...props} />
    </PlayerPanel>
  );
}

/** The room a line has: before its words, its time, and at its top. */
const row = {
  get time(): number {
    return tv() ? 60 : 50;
  },
  get ends(): number {
    return tv() ? space.md : space.sm;
  },
  get main(): number {
    return tv() ? type.title : type.body;
  },
  get second(): number {
    return tv() ? type.body : type.caption;
  },
};
/** The time stands over the words in text this much larger. */
const TIME_OVER = 1.55;
/** The most sentence translations kept for the list. */
const WHOLE_KEPT = 500;

/** How strong the second words of the line playing are. */
const PLAYING_SECOND = 0.85;

/** One line: its time, its words and the second subtitle's under them, its
 * recording beside the original, and Copy (`_row`). */
function Line(props: {
  line: SubtitleLine;
  query: string;
  playing: boolean;
  /** Read by whole sentence: the sentences translated as a whole, kept. */
  whole?: Map<string, Promise<string>>;
  /** The pointer or a finger is on it: its menu opens for this one. */
  onPointed: () => void;
  onPress: () => void;
  onCopy: () => void;
}) {
  const line = () => props.line;
  const time = () => (
    <Text
      class={props.playing ? 'text-primary' : 'text-muted-foreground'}
      style={{
        fontSize: type.caption,
        lineHeight: 16,
        fontWeight: props.playing ? '700' : '500',
        fontVariant: ['tabular-nums'],
      }}
    >
      {clockAt(line().start)}
    </Text>
  );
  const made = signal<{of: string; words: string}>({of: '', words: ''});
  effect(() => {
    const kept = props.whole;
    const text = line().text;
    if (!kept) return;
    const target = translateTarget();
    const key = `${target}|${text}`;
    let job = kept.get(key);
    if (!job) {
      job = translateForeign(
        text,
        target,
        [target],
        chineseAsOne(),
        true,
        Church.playing(),
      ).catch(() => '');
      kept.set(key, job);
      if (kept.size > WHOLE_KEPT) kept.delete(kept.keys().next().value!);
    }
    // A cell is given other lines: an older line's answer is not kept.
    let wanted = true;
    cleanup(() => (wanted = false));
    void job.then(words => wanted && made.set({of: key, words}));
  });
  /** The words under the line: the sentence's translation once it came. */
  const under = () =>
    (props.whole &&
      made().of === `${translateTarget()}|${line().text}` &&
      made().words) ||
    line().second;
  const over = () => fontScale() > TIME_OVER;
  const quiet = () =>
    props.playing
      ? tint('selected-foreground', PLAYING_SECOND)
      : token('muted-foreground');
  return (
    <View
      style={{
        paddingHorizontal: tv() ? space.lg : space.md,
        paddingVertical: 2,
      }}
    >
      <Pressable
        accessibilityLabel={`${clockAt(line().start)}, ${line().text}`}
        accessibilityState={{selected: props.playing}}
        onMouseEnter={props.onPointed}
        onPressDown={props.onPointed}
        onFocusIn={props.onPointed}
        onPress={felt(props.onPress)}
        style={{
          flexDirection: 'row',
          alignItems: 'flex-start',
          paddingStart: space.md,
          paddingEnd: space.xs,
          paddingVertical: row.ends,
          borderWidth: 1,
          borderColor: props.playing ? token('border') : 'transparent',
          borderStartWidth: props.playing ? 3 : 1,
          borderStartColor: props.playing ? token('primary') : 'transparent',
        }}
      >
        <If when={!over()}>
          <View style={{width: row.time, paddingTop: 2, marginEnd: space.xs}}>
            {time()}
          </View>
        </If>
        <View style={{flex: 1, gap: space.xs}}>
          <If when={over()}>{time()}</If>
          <LineWords
            line={line()}
            text={line().text}
            other={line().second ?? ''}
            query={props.query}
            size={row.main}
            bold={props.playing}
            color={
              props.playing ? token('selected-foreground') : token('foreground')
            }
          />
          <If when={under()}>
            {second => (
              <LineWords
                line={line()}
                text={second()}
                other={line().text}
                query={props.query}
                size={row.second}
                color={quiet()}
              />
            )}
          </If>
        </View>
        <If when={linePlayer()?.taken(line().start)}>
          <Button
            label={tr('Compare with the original')}
            icon="userSound"
            iconOnly
            active
            size={tv() ? undefined : 'sm'}
            iconSize={tv() ? 20 : 16}
            variant="ghost"
            onPress={() => linePlayer()?.compare(line().start)}
          />
        </If>
        <If when={!tv()}>
          <Button
            label={tr('Copy')}
            icon="copy"
            iconOnly
            size="sm"
            width={fingers() ? control.md : undefined}
            height={fingers() ? control.md : undefined}
            iconSize={16}
            variant="ghost"
            onPress={felt(props.onCopy)}
          />
        </If>
      </Pressable>
    </View>
  );
}

/** One of a line's two texts: while learning its words, a press on one of
 * which opens its card, with a mark where only one of them is new; else as
 * it is, the search marked (`_line`). */
function LineWords(props: {
  line: SubtitleLine;
  text: string;
  /** The other text of the line. */
  other: string;
  query: string;
  size: number;
  color: string;
  bold?: boolean;
}) {
  const words = () =>
    props.query || !learningMode() || !learningState().anyDictionary
      ? undefined
      : (WordCards.line(props.text) ?? undefined);
  return (
    <If
      when={words()}
      else={
        <Marked
          text={props.text}
          query={props.query}
          color={props.color}
          size={props.size}
          bold={props.bold}
        />
      }
    >
      {pieces => (
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            gap: space.xs,
          }}
        >
          <View style={{flexShrink: 1}}>
            <RubyLine
              words={pieces()}
              size={props.size}
              color={props.color}
              bold={!!props.bold}
              ground={onPage}
              onWords={(first, last, anchor) =>
                openWord({
                  sentence: props.text,
                  first,
                  last,
                  translation: props.other,
                  at: props.line.start,
                  anchor,
                })
              }
            />
          </View>
          <If when={learningState().unlocked && oneNew(pieces())}>
            <View
              accessible
              accessibilityLabel={ONE_NEW()}
              tooltip={tip(ONE_NEW())}
              onMouseEnter={rests}
            >
              <StateChip label="+1" color={token('primary')} />
            </View>
          </If>
        </View>
      )}
    </If>
  );
}

const ONE_NEW = () =>
  tr('One new word in this line: the easiest line to learn from');

/** [text] with each place it has [query] marked (`_marked`). */
function Marked(props: {
  text: string;
  query: string;
  color: string;
  size: number;
  bold?: boolean;
}) {
  const parts = () => {
    const q = props.query;
    const lower = props.text.toLowerCase();
    // Lower case can change a string's length; marking then would be off.
    if (!q || lower.length !== props.text.length)
      return [{text: props.text, hit: false}];
    const out: {text: string; hit: boolean}[] = [];
    let at = 0;
    for (
      let found = lower.indexOf(q);
      found >= 0;
      found = lower.indexOf(q, found + q.length)
    ) {
      if (found > at) out.push({text: props.text.slice(at, found), hit: false});
      out.push({text: props.text.slice(found, found + q.length), hit: true});
      at = found + q.length;
    }
    if (at < props.text.length)
      out.push({text: props.text.slice(at), hit: false});
    return out;
  };
  return (
    <Text
      style={{
        color: props.color,
        fontSize: props.size,
        lineHeight: props.size * 1.45,
        fontWeight: props.bold ? '600' : '400',
      }}
    >
      {parts().map(p =>
        p.hit ? (
          <Text class="bg-primary/30 text-foreground">{p.text}</Text>
        ) : (
          p.text
        ),
      )}
    </Text>
  );
}
