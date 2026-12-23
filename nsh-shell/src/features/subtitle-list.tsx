import {
  computed,
  cleanup,
  Clipboard,
  effect,
  keymap,
  List,
  type ListRef,
  resource,
  signal,
  Text,
  View,
} from 'nsh';
import {
  type Playable,
  type SubtitleLine,
  SubtitleList,
  WordCards,
} from 'lumtub-native';
import {clock} from '../app/clock';
import {learningState} from '../app/learning';
import {navigate, playing} from '../app/nav';
import {say} from '../app/say';
import {tr, trMessage, trFileMessage} from '../app/l10n';
import {watchesLikePhone} from '../app/form';
import {
  learningMode,
  SUBTITLE_LIST_MODES,
  type SubtitleListMode,
  subtitleListMode,
  useSubtitleListMode,
} from '../app/preferences';
import {
  Button,
  Choice,
  Notice,
  Pressable,
  SearchField,
  space,
  STATE_LAYER,
  Spinner,
  StateChip,
  type,
  WORD_COLORS,
} from '../ui';
import {explainLine} from './line-explanation';
import {SpeechOffer} from './speech-offer';
import {noteDraft} from './video-notes';
import {felt} from '../app/haptics';

/** The list's width beside the picture (`showSubtitleList`). */
const WIDTH = 430;
/** Searching thousands of lines waits for this pause in typing, in ms. */
const TYPING_PAUSE = 250;
/** Where the playing line is kept: a third of the way down. */
const READING_PLACE = 0.3;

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
function oneNew(text: string): boolean {
  const words = (WordCards.line(text) ?? []).filter(w => w.isWord);
  return words.length >= 3 && words.filter(w => w.unknown).length === 1;
}

/** Whether lines are marked for new words: while learning, with a
 * dictionary to tell the words by. */
const marksNew = () =>
  learningMode() && learningState().unlocked && learningState().anyDictionary;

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
 * and saved as CSV. */
export function SubtitleListPanel(props: {
  of: SubtitleListSource;
  position: number;
  onSeek: (seconds: number) => void;
  onClose: () => void;
  /** Set for a video without subtitles, to offer speech recognition in place of the
   * list; [onDone] gets the place of the subtitle made. */
  offer?: {playable: Playable; onDone: (index: number) => void};
  /** In a tab of the watch page: no title or close button, and it fills
   * the room it is given in place of laying over the picture. */
  inline?: boolean;
}) {
  if (!props.inline) cleanup(keymap.bind({escape: props.onClose}));
  const lines = resource(
    () =>
      [
        props.of.source,
        props.of.first,
        props.of.second,
        subtitleListMode(),
        bySentence(),
      ] as const,
    async ([source, first, second, mode, sentences]) =>
      SubtitleList.lines(source, first, second, mode, sentences),
  );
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
  let list: ListRef | undefined;

  const all = () => lines() ?? [];
  /** The places of the lines shown: those that match the search. */
  const shown = computed(() => {
    const q = query();
    const rows = all();
    return q
      ? rows.flatMap((l, i) =>
          l.text.toLowerCase().includes(q) ||
          (l.second ?? '').toLowerCase().includes(q)
            ? [i]
            : [],
        )
      : rows.map((_, i) => i);
  });
  const current = computed(() => lineAt(all(), props.position));
  effect(() => {
    const at = shown().indexOf(current());
    if (follow() && !query() && at >= 0)
      list?.scrollToIndex({
        index: at,
        animated: true,
        viewPosition: READING_PLACE,
      });
  });
  const both = () => props.of.first >= 0 && props.of.second >= 0;

  function step(by: number) {
    const places = shown();
    if (places.length === 0) return;
    const at = places.indexOf(current());
    const from = at >= 0 ? at : match();
    const next =
      from < 0
        ? by > 0
          ? 0
          : places.length - 1
        : (from + by + places.length) % places.length;
    match.set(next);
    props.onSeek(all()[places[next]].start);
    list?.scrollToIndex({
      index: next,
      animated: true,
      viewPosition: READING_PLACE,
    });
  }
  function copy(line: SubtitleLine) {
    void Clipboard.writeText(
      [line.text, line.second].filter(t => t).join('\n'),
    ).then(() => say(tr('Subtitle copied')));
  }
  /** The lines on either side of line [i], for reading it in place. */
  const around = (i: number) => [
    ...all()
      .slice(Math.max(0, i - 3), i)
      .map(l => l.text),
    ...all()
      .slice(i + 1, i + 4)
      .map(l => l.text),
  ];
  const videoTitle = () => {
    const now = playing();
    return now && 'video' in now ? now.video.title : '';
  };
  /** Has line [i], or the [part] of it selected, explained. */
  function explain(i: number, part?: string) {
    explainLine({
      text: part ?? all()[i].text,
      title: videoTitle(),
      around: part ? [all()[i].text, ...around(i)] : around(i),
      video: props.of.id,
      at: all()[i].start,
    });
  }
  /** A note on line [i], as the subtitles' words and the second line, or
   * on the [part] of it selected. */
  function note(i: number, part?: string) {
    const line = all()[i];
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
  async function exportCsv() {
    try {
      const path = await SubtitleList.export(
        props.of.source,
        props.of.first,
        props.of.second,
        subtitleListMode(),
        bySentence(),
        props.of.id,
      );
      say(tr('Saved to {0}', path));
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
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.xs}}>
        <View style={{flex: 1}}>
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
          variant="ghost"
          active={bySentence()}
          onPress={felt(() => (bySentence.set(!bySentence()), match.set(-1)))}
        />
        <Button
          label={tr('Export as CSV')}
          icon="downloadSimple"
          iconOnly
          variant="ghost"
          onPress={() => void exportCsv()}
        />
      </View>
      <If when={both()}>
        <Choice
          label={tr('List shows')}
          items={SUBTITLE_LIST_MODES.map(m => ({
            value: m.id,
            title: tr(m.name),
          }))}
          value={subtitleListMode()}
          onChange={v => useSubtitleListMode(v as SubtitleListMode)}
        />
      </If>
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
            {shown().length === 0
              ? '0'
              : `${Math.max(0, match()) + 1}/${shown().length}`}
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
    <View
      class={
        props.inline
          ? ''
          : watchesLikePhone()
            ? 'bg-popover border-t border-border'
            : 'bg-popover border-l border-border'
      }
      style={
        props.inline
          ? {flex: 1}
          : {
              position: 'absolute',
              top: 0,
              right: 0,
              bottom: 0,
              width: watchesLikePhone() ? '100%' : WIDTH,
              maxWidth: '100%',
            }
      }
      onPress={props.inline ? undefined : () => undefined}
    >
      <If when={!props.inline}>
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            paddingLeft: space.lg,
            paddingRight: space.xs,
            paddingVertical: space.xs,
          }}
        >
          <Text
            role="header"
            class="text-popover-foreground"
            style={{fontSize: type.title, fontWeight: '600', flex: 1}}
          >
            {tr('Subtitle list')}
          </Text>
          <Button
            label={tr('Close (Esc)')}
            icon="x"
            iconOnly
            variant="ghost"
            onPress={props.onClose}
          />
        </View>
      </If>
      {header}
      <View class="border-t border-border" style={{flex: 1}}>
        <If
          when={!lines.loading()}
          else={
            <View
              style={{flex: 1, alignItems: 'center', justifyContent: 'center'}}
            >
              <Spinner label={tr('Loading…')} />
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
            <List
              ref={(r: ListRef) => (list = r)}
              each={shown()}
              keyExtractor={i => String(i)}
              style={{flex: 1}}
              contentClass="pt-1 pb-16"
              onWheel={() => follow.set(false)}
              onTouchStart={() => follow.set(false)}
            >
              {i => (
                <Line
                  line={all()[i()]}
                  query={query()}
                  playing={i() === current()}
                  onPress={() => (
                    follow.set(true),
                    props.onSeek(all()[i()].start)
                  )}
                  onCopy={() => copy(all()[i()])}
                  onExplain={part => explain(i(), part)}
                  onNote={part => note(i(), part)}
                  oneNew={marksNew() && oneNew(all()[i()].text)}
                />
              )}
            </List>
            <If when={!follow()}>
              <View
                style={{
                  position: 'absolute',
                  left: 0,
                  right: 0,
                  bottom: space.md,
                  alignItems: 'center',
                }}
              >
                <Button
                  label={tr('Back to the current line')}
                  icon="crosshair"
                  variant="secondary"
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

/** One line: its time, its words with the search marked, the second
 * subtitle's under them, and Copy (`_row`). */
function Line(props: {
  line: SubtitleLine;
  query: string;
  playing: boolean;
  onPress: () => void;
  onCopy: () => void;
  /** The whole line, or the part of it selected. */
  onExplain: (part?: string) => void;
  onNote: (part?: string) => void;
  /** One word of the line is new: the easiest line to learn from. */
  oneNew: boolean;
}) {
  /** What is selected of the words, for the selection's own menu. */
  let part = '';
  return (
    <View
      class={
        props.playing
          ? 'bg-selected rounded-(--radius)'
          : `rounded-(--radius) ${STATE_LAYER}`
      }
      style={{
        flexDirection: 'row',
        alignItems: 'flex-start',
        marginHorizontal: space.sm,
        paddingLeft: space.md,
        paddingVertical: space.sm,
        gap: space.xs,
      }}
    >
      <Pressable
        look="plain"
        accessibilityLabel={`${clock(props.line.start)}, ${props.line.text}`}
        style={{flex: 1, flexDirection: 'row', gap: space.xs}}
        onPress={felt(props.onPress)}
      >
        <Text
          class="text-muted-foreground"
          style={{
            width: 50,
            fontSize: type.caption,
            fontVariant: ['tabular-nums'],
            paddingTop: 2,
          }}
        >
          {clock(props.line.start)}
        </Text>
        <View
          selectable
          selectionMenu={[
            {
              label: tr('Explain the selection with AI'),
              onSelect: () => props.onExplain(part),
            },
            {
              label: tr('Save the selection as a note'),
              onSelect: () => props.onNote(part),
            },
          ]}
          onSelectionChange={e => {
            part = e.text.trim();
          }}
          style={{flex: 1, gap: 2}}
        >
          <Marked
            text={props.line.text}
            query={props.query}
            class={
              props.playing ? 'text-selected-foreground' : 'text-foreground'
            }
            size={type.body}
          />
          <If when={props.line.second}>
            <Marked
              text={props.line.second ?? ''}
              query={props.query}
              class="text-muted-foreground"
              size={type.caption}
            />
          </If>
        </View>
      </Pressable>
      <If when={props.oneNew}>
        <View
          accessible
          accessibilityLabel={tr(
            'One new word in this line: the easiest line to learn from',
          )}
        >
          <StateChip label="+1" color={WORD_COLORS.unknown} />
        </View>
      </If>
      <Choice
        label={tr('More')}
        icon="dotsThreeVertical"
        items={[
          {value: 'copy', title: tr('Copy')},
          {value: 'explain', title: tr('Explain with AI')},
          {value: 'note', title: tr('Save as note')},
        ]}
        value=""
        onChange={action =>
          action === 'copy'
            ? props.onCopy()
            : action === 'explain'
              ? props.onExplain()
              : props.onNote()
        }
      />
    </View>
  );
}

/** [text] with each place it has [query] marked (`_marked`). */
function Marked(props: {
  text: string;
  query: string;
  class: string;
  size: number;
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
      class={`${props.class} select-text`}
      style={{fontSize: props.size, lineHeight: props.size * 1.4}}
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
