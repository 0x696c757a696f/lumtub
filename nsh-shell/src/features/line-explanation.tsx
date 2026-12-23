// A subtitle line explained by the AI, in a dialog of its own or pinned
// beside the video (lib/ui/learning/line_explanation.dart
// `showLineExplanation`, `ExplanationDock`).
import {
  Clipboard,
  effect,
  Scroll,
  signal,
  Text,
  untracked,
  View,
  windowSize,
} from 'nsh';
import {LearningExport, Reviews, WordCards} from 'lumtub-native';
import {felt} from '../app/haptics';
import {isPhone, touchFirst} from '../app/form';
import {learningState, refreshLearning} from '../app/learning';
import {showLocked} from '../app/learning-buy';
import {language, tr, trMessage} from '../app/l10n';
import {playing, type WatchTarget} from '../app/nav';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {noteDraft} from './video-notes';
import {
  Button,
  explanationOf,
  Explanation,
  LineExplanation,
  Modal,
  OnOff,
  Panel,
  Spinner,
  space,
  type,
} from '../ui';

/** A line to explain: with the lines on either side, and the video and the
 * second (from its start) it is said at, for what is saved of it. */
interface Line {
  text: string;
  title: string;
  around: string[];
  video: string;
  at: number;
}

/** The line asked about; none while the dialog is closed. */
export const explained = signal<Line | undefined>(undefined);

const answer = signal<Explanation | 'busy' | undefined>(undefined);
const problem = signal('');
/** The panel stands beside the video, which plays on; asking about another
 * line explains it here. */
const pinned = signal(false);
/** The model's reply behind [answer], for the text of it. */
let reply = '';
/** The language of the line, "" when no dictionary reads it: its words are
 * then not read aloud or offered for the book. */
const tongue = signal('');
/** The words of the answer put in the vocabulary book here, and their keys. */
const added = signal<{word: string; key: string}[]>([]);
/** The line kept as a card of its own, "" while it is not. */
const kept = signal('');
const reviewOff = signal(false);
const sending = signal(false);

/** Reads whether the line is kept in the book. */
function readKept(text: string): void {
  const key = WordCards.lineKept(tongue() || 'en', text.trim());
  kept.set(key);
  reviewOff.set(
    key !== '' && Reviews.book().find(c => c.key === key)?.reviewOff === true,
  );
}

function saveLine(line: Line, found: Explanation): void {
  if (!learningState().unlocked) return showLocked();
  WordCards.addLine(
    tongue() || 'en',
    line.text,
    found.translation,
    found.meaning,
    line.video,
    line.title,
    Math.round(line.at * 1000),
  );
  refreshLearning();
  readKept(line.text);
}

function addWord(line: Line, word: Explanation['words'][number]): void {
  if (!learningState().unlocked) return showLocked();
  const found = answer();
  const isNew = WordCards.add(
    tongue(),
    word.word,
    word.reading,
    word.meaning,
    line.text,
    found && found !== 'busy' ? found.translation : '',
    line.video,
    line.title,
    Math.round(line.at * 1000),
  );
  // The card just added is the newest of the book.
  const key = isNew ? (Reviews.recent()[0]?.key ?? '') : '';
  added.set([...added(), {word: word.word, key}]);
  refreshLearning();
}

async function toAnki(): Promise<void> {
  sending.set(true);
  try {
    const count = await LearningExport.ankiSend(
      added()
        .map(a => a.key)
        .filter(Boolean),
    );
    say(
      count === 0
        ? tr('Nothing new: these words are in the Lumtub deck already')
        : tr('{0} words added to the Lumtub deck in Anki', count),
    );
  } catch (error) {
    say(trMessage(error));
  } finally {
    sending.set(false);
  }
}

/** The answer as text, to copy or keep in a note. */
const plain = () =>
  WordCards.plainExplanation(reply, [
    tr('Its parts'),
    tr('How it is built'),
    tr('Why it is said this way'),
    tr('Other ways to say it'),
    tr('Common mistakes'),
    tr('Words to learn'),
  ]);

function saveNote(line: Line): void {
  noteDraft.set({
    video: line.video,
    title: line.title,
    at: line.at,
    quote: line.text,
    body: plain(),
    onDone: saved => {
      if (saved && explained() === line) explained.set(undefined);
    },
  });
}

const videoOf = (target: WatchTarget | undefined) =>
  target && ('video' in target ? target.video.id : target.playable);

async function ask(fresh: boolean): Promise<void> {
  const line = explained();
  if (!line) return;
  answer.set('busy');
  problem.set('');
  try {
    const json = await WordCards.explain(
      line.text,
      language(),
      line.title,
      [],
      line.around,
      fresh,
    );
    if (explained() !== line) return;
    reply = json;
    answer.set(explanationOf(json));
  } catch (error) {
    if (explained() !== line) return;
    answer.set(undefined);
    problem.set(trMessage(error));
  }
}

/** Explains [line], read with the lines [around] it, in the dialog. */
export function explainLine(line: Line): void {
  tongue.set(WordCards.line(line.text)?.find(w => w.isWord)?.language ?? '');
  added.set([]);
  sending.set(false);
  readKept(line.text);
  explained.set(line);
  void ask(false);
}

/** The line kept as a card, or the button that keeps it (`_SaveLine`). */
function SaveLine(props: {line: Line; found: Explanation}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        flexWrap: 'wrap',
        alignItems: 'center',
        gap: space.md,
      }}
    >
      <If
        when={kept()}
        else={
          <Button
            label={tr('Save this line')}
            icon="plus"
            size="sm"
            onPress={felt(() => saveLine(props.line, props.found))}
          />
        }
      >
        <Text class="text-foreground" style={{fontSize: type.body}}>
          {tr('Line saved')}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr("Save only, don't review")}
        </Text>
        <OnOff
          label={tr("Save only, don't review")}
          checked={reviewOff()}
          onChange={off => {
            Reviews.setReviewOff(kept(), off);
            reviewOff.set(off);
          }}
        />
      </If>
    </View>
  );
}

function Answer(props: {line: Line}) {
  return (
    <>
      <Text
        class="text-foreground select-text"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {props.line.text}
      </Text>
      <If when={answer() === 'busy'}>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <Spinner size={16} />
          <Text class="text-muted-foreground" style={{fontSize: type.body}}>
            {tr('Asking AI…')}
          </Text>
        </View>
      </If>
      <If when={problem()}>
        <Text
          role="alert"
          class="text-destructive select-text"
          style={{fontSize: type.caption}}
        >
          {problem()}
        </Text>
      </If>
      <If when={answer() !== 'busy' && answer()}>
        {found => (
          <>
            <SaveLine line={props.line} found={found() as Explanation} />
            <LineExplanation
              explanation={found() as Explanation}
              added={added().map(a => a.word)}
              onAdd={tongue() ? word => addWord(props.line, word) : undefined}
            />
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {tr('Explained from this line and the lines around it')}
            </Text>
            <View
              style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}
            >
              <Button
                label={tr('Copy')}
                icon="copy"
                size="sm"
                onPress={() =>
                  void Clipboard.writeText(plain()).then(() =>
                    say(tr('Copied')),
                  )
                }
              />
              <Button
                label={tr('Save as note')}
                icon="notePencil"
                size="sm"
                onPress={() => saveNote(props.line)}
              />
              <If when={!touchFirst && added().some(a => a.key)}>
                <Button
                  label={tr('Send {0} words to Anki', added().length)}
                  icon="cards"
                  size="sm"
                  variant="primary"
                  busy={sending()}
                  onPress={() => void toAnki()}
                />
              </If>
            </View>
          </>
        )}
      </If>
    </>
  );
}

export function LineExplanationHost() {
  const close = () => (pinned.set(false), explained.set(undefined));
  let pinnedFor: ReturnType<typeof videoOf>;
  // The pinned panel closes by itself when another video plays.
  effect(() => {
    const video = videoOf(playing());
    untracked(() => {
      if (pinned() && video !== pinnedFor) close();
    });
  });
  const pin = () => {
    pinnedFor = videoOf(untracked(playing));
    pinned.set(!pinned());
  };
  const actions = () => (
    <>
      <If when={!isPhone() && !tv()}>
        <Button
          label={pinned() ? tr('Unpin') : tr('Pin beside the video')}
          icon="pushPin"
          iconOnly
          fill={pinned()}
          variant="ghost"
          active={pinned()}
          onPress={pin}
        />
      </If>
      <If when={tongue()}>
        <Button
          label={tr('Hear the line')}
          icon="speakerHigh"
          iconOnly
          variant="ghost"
          onPress={() => {
            const line = explained();
            if (line) void WordCards.say(line.text, tongue(), 100);
          }}
        />
      </If>
      <Button
        label={tr('Ask again')}
        icon="arrowsClockwise"
        variant="ghost"
        onPress={() => void ask(true)}
      />
      <Button label={tr('Close')} variant="ghost" onPress={close} />
    </>
  );
  return (
    <If when={explained()}>
      {line => (
        <If
          when={pinned()}
          else={
            <Modal
              open
              title={tr('Explain with AI')}
              width={520}
              onClose={close}
              actions={actions()}
            >
              <Answer line={line()} />
            </Modal>
          }
        >
          <View
            style={{
              position: 'absolute',
              right: space.md,
              top: space.md,
              bottom: space.md,
              width: 420,
              maxWidth: '92%',
              justifyContent: 'center',
              pointerEvents: 'box-none',
            }}
          >
            <Panel>
              <View
                accessibilityLabel={tr('Explain with AI')}
                style={{gap: space.md}}
              >
                <Scroll
                  style={{
                    maxHeight: Math.max(160, windowSize().height - 240),
                  }}
                >
                  <View style={{gap: space.md}}>
                    <Answer line={line()} />
                  </View>
                </Scroll>
                <View
                  style={{
                    flexDirection: 'row',
                    justifyContent: 'flex-end',
                    gap: space.sm,
                  }}
                >
                  {actions()}
                </View>
              </View>
            </Panel>
          </View>
        </If>
      )}
    </If>
  );
}
