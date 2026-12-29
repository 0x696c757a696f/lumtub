// The person's notes on the playing video, under its AI summary
// (lib/ui/video_notes.dart `VideoNotesList`, `showNoteEditor`).
import {Clipboard, resource, signal, Text, View} from 'nsh';
import {Notes, Summary, type VideoNote} from 'lumtub-native';
import {clockAt} from '../app/clock';
import {language, tr, trMessage} from '../app/l10n';
import {playingAt} from '../app/nav';
import {say} from '../app/say';
import {
  dismiss,
  Button,
  Choice,
  ErrorBanner,
  Modal,
  Pressable,
  space,
  TextField,
  type,
} from '../ui';

/** [notes] on the video [title] as Markdown, for copying (`notesText`). */
function notesText(title: string, notes: VideoNote[]): string {
  const time = (note: VideoNote) => clockAt(note.at / 1000);
  return [
    `# ${title}`,
    ...notes.map(note =>
      [
        note.quote
          ? `> [${time(note)}] ${note.quote.replaceAll('\n', ' ')}`
          : `[${time(note)}]`,
        ...(note.body ? [note.body] : []),
      ].join('\n\n'),
    ),
  ].join('\n\n');
}

/** Counts each note kept or deleted, for lists to read again. */
export const notesChanged = signal(0);

/** The note the save-a-note key asks for: kept here for [NoteHost]. */
export const noteDraft = signal<
  | {
      video: string;
      title: string;
      at: number;
      quote: string;
      /** What the person's part starts with. */
      body?: string;
      /** The lines said before and after, for making the quote whole. */
      before?: string[];
      after?: string[];
      onDone: (kept: boolean) => void;
    }
  | undefined
>(undefined);

/** Asks for a note on the playing video, as the app's own dialog. */
export function NoteHost() {
  return (
    <If when={noteDraft()}>
      {draft => (
        <NoteEditor
          {...draft()}
          onDone={kept => {
            if (kept) notesChanged.set(notesChanged() + 1);
            noteDraft.set(undefined);
            draft().onDone(kept);
          }}
        />
      )}
    </If>
  );
}

/** A note on the playing video at [at] seconds, or a change to [note]:
 * the subtitle words and what the person has to say. */
function NoteEditor(props: {
  video: string;
  title: string;
  at: number;
  note?: VideoNote;
  quote?: string;
  body?: string;
  before?: string[];
  after?: string[];
  onDone: (kept: boolean) => void;
}) {
  const quote = signal(props.note?.quote ?? props.quote ?? '');
  const body = signal(props.note?.body ?? props.body ?? '');
  const error = signal('');
  const busy = signal(false);
  /** AI makes [what] and puts it in [into]; it fails with a sentence. */
  const asking = async (
    what: Promise<string>,
    into: (text: string) => void,
  ) => {
    busy.set(true);
    error.set('');
    try {
      const made = await what;
      if (made) into(made);
    } catch (failure) {
      error.set(trMessage(failure));
    } finally {
      busy.set(false);
    }
  };
  const wholeSentence = () =>
    asking(
      Summary.completeQuote(
        quote(),
        props.title,
        props.before ?? [],
        props.after ?? [],
      ),
      quote.set,
    );
  const tidy = () =>
    asking(Summary.tidyNote(quote(), body(), language()), body.set);
  const save = () => {
    if (!quote().trim() && !body().trim()) return;
    try {
      Notes.keep(
        props.note?.id ?? 0,
        props.video,
        props.title,
        props.note?.at ?? props.at * 1000,
        quote(),
        body(),
      );
    } catch (failure) {
      error.set(trMessage(String(failure)));
      return;
    }
    say(tr('Note saved'));
    dismiss(() => props.onDone(true));
  };
  const completes =
    Summary.can() &&
    ((props.before ?? []).length > 0 || (props.after ?? []).length > 0);
  const completing = () => (
    <Button
      label={tr('Make it a whole sentence with AI')}
      icon="sparkle"
      iconOnly
      variant="ghost"
      disabled={busy()}
      onPress={() => void wholeSentence()}
    />
  );
  return (
    <Modal
      open
      icon="notePencil"
      title={
        props.note ? tr('Edit note') : tr('Note at {0}', clockAt(props.at))
      }
      width={528}
      onClose={() => props.onDone(false)}
      actions={
        <>
          <If when={Summary.can()}>
            <Button
              label={tr('Tidy up with AI')}
              icon="sparkle"
              variant="ghost"
              disabled={busy()}
              onPress={() => void tidy()}
            />
          </If>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onDone(false))}
          />
          <Button
            label={tr('Save')}
            variant="primary"
            disabled={busy()}
            onPress={save}
          />
        </>
      }
    >
      <TextField
        label={tr('Said in the video')}
        help={tr('Cut it down to the part that matters')}
        value={quote()}
        most={6}
        end={completes ? completing : undefined}
        onChange={quote.set}
      />
      <View style={{height: space.lg}} />
      <TextField
        label={tr('Your note')}
        labelTop
        value={body()}
        lines={3}
        most={12}
        autoFocus={!(props.note?.body ?? props.body ?? '')}
        onChange={body.set}
      />
      <If when={error()}>
        {text => (
          <View style={{paddingTop: space.md}}>
            <ErrorBanner text={text()} />
          </View>
        )}
      </If>
    </Modal>
  );
}

/** The line at the start of the words quoted. */
const QUOTE_EDGE = 3;

/** The notes on video [props.video], in the order of the video: a press
 * goes to the moment, each can be changed or deleted, all can be copied. */
export function VideoNotesList(props: {
  video: string;
  title: string;
  onSeek: (seconds: number) => void;
}) {
  const changed = signal(0);
  const notes = resource(
    () => `${props.video} ${changed()} ${notesChanged()}`,
    async () => Notes.of(props.video),
  );
  const editing = signal<{note?: VideoNote; at: number} | undefined>(undefined);
  const list = () => notes() ?? [];
  return (
    <View>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <Text
          class="text-foreground"
          style={{
            fontSize: type.body,
            lineHeight: 20,
            fontWeight: '600',
            flex: 1,
          }}
        >
          {tr('My notes')}
        </Text>
        <If when={list().length > 0}>
          <Button
            label={tr('Copy all notes')}
            icon="copy"
            iconOnly
            variant="ghost"
            size="sm"
            onPress={() =>
              void Clipboard.writeText(notesText(props.title, list())).then(
                () => say(tr('Notes copied')),
              )
            }
          />
        </If>
        <Button
          label={tr('Add a note here')}
          icon="plus"
          iconOnly
          variant="ghost"
          size="sm"
          onPress={() => editing.set({at: playingAt()})}
        />
      </View>
      <If when={list().length === 0}>
        <Text
          class="text-muted-foreground"
          style={{
            fontSize: type.caption,
            lineHeight: 18,
            paddingTop: space.xs,
          }}
        >
          {tr(
            'Right-click or long-press a line in the subtitle list to explain it with AI or keep it as a note.',
          )}
        </Text>
      </If>
      <Each of={list()}>
        {note => (
          <View
            style={{
              flexDirection: 'row',
              alignItems: 'flex-start',
              paddingTop: space.sm,
            }}
          >
            <View style={{flex: 1, gap: space.xs}}>
              <Pressable
                look="row"
                accessibilityLabel={`${clockAt(note().at / 1000)} ${note().quote}`}
                onPress={() => props.onSeek(note().at / 1000)}
              >
                <View
                  class="border-border"
                  style={{
                    flex: 1,
                    borderStartWidth: QUOTE_EDGE,
                    paddingStart: space.md,
                  }}
                >
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.body, lineHeight: 21}}
                  >
                    <Text
                      class="text-primary"
                      style={{fontVariant: ['tabular-nums']}}
                    >
                      {`${clockAt(note().at / 1000)}  `}
                    </Text>
                    {note().quote}
                  </Text>
                </View>
              </Pressable>
              <If when={note().body}>
                <Text
                  class="text-foreground select-text"
                  style={{fontSize: type.body, lineHeight: 21}}
                >
                  {note().body}
                </Text>
              </If>
            </View>
            <Choice
              label={tr('More')}
              icon="dotsThreeVertical"
              bare
              items={[
                {value: 'edit', title: tr('Edit')},
                {value: 'delete', title: tr('Delete')},
              ]}
              value=""
              onChange={action => {
                if (action === 'edit') editing.set({note: note(), at: 0});
                else {
                  Notes.forget(note().id);
                  changed.set(changed() + 1);
                }
              }}
            />
          </View>
        )}
      </Each>
      <If when={editing()}>
        {edit => (
          <NoteEditor
            video={props.video}
            title={props.title}
            at={edit().at}
            note={edit().note}
            onDone={kept => {
              editing.set(undefined);
              if (kept) changed.set(changed() + 1);
            }}
          />
        )}
      </If>
    </View>
  );
}
