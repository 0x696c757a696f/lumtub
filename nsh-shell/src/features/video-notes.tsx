// The person's notes on the playing video, under its AI summary
// (lib/ui/video_notes.dart `VideoNotesList`, `showNoteEditor`).
import {Clipboard, resource, signal, Text, View} from 'nsh';
import {Button as BaseButton} from 'nsh/base';
import {Notes, type VideoNote} from 'lumtub-native';
import {clock} from '../app/clock';
import {tr, trMessage} from '../app/l10n';
import {playingAt} from '../app/nav';
import {say} from '../app/say';
import {Button, Choice, Modal, space, TextField, type} from '../ui';

/** [notes] on the video [title] as Markdown, for copying (`notesText`). */
function notesText(title: string, notes: VideoNote[]): string {
  const time = (note: VideoNote) => clock(note.at / 1000);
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

/** A note on the playing video at [at] seconds, or a change to [note]:
 * the subtitle words and what the person has to say. */
function NoteEditor(props: {
  video: string;
  title: string;
  at: number;
  note?: VideoNote;
  onDone: (kept: boolean) => void;
}) {
  const quote = signal(props.note?.quote ?? '');
  const body = signal(props.note?.body ?? '');
  const error = signal('');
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
    props.onDone(true);
  };
  return (
    <Modal
      open
      title={props.note ? tr('Edit note') : tr('Note at {0}', clock(props.at))}
      width={480}
      onClose={() => props.onDone(false)}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => props.onDone(false)}
          />
          <Button label={tr('Save')} variant="primary" onPress={save} />
        </>
      }
    >
      <TextField
        label={tr('Said in the video')}
        help={tr('Cut it down to the part that matters')}
        value={quote()}
        lines={3}
        onChange={quote.set}
      />
      <TextField
        label={tr('Your note')}
        value={body()}
        lines={5}
        autoFocus={!(props.note?.body ?? '')}
        onChange={body.set}
      />
      <If when={error()}>
        <Text
          role="alert"
          class="text-destructive select-text"
          style={{fontSize: type.caption}}
        >
          {error()}
        </Text>
      </If>
    </Modal>
  );
}

/** The notes on video [props.video], in the order of the video: a press
 * goes to the moment, each can be changed or deleted, all can be copied. */
export function VideoNotesList(props: {
  video: string;
  title: string;
  onSeek: (seconds: number) => void;
}) {
  const changed = signal(0);
  const notes = resource(
    () => `${props.video} ${changed()}`,
    async () => Notes.of(props.video),
  );
  const editing = signal<{note?: VideoNote; at: number} | undefined>(undefined);
  const list = () => notes() ?? [];
  return (
    <View style={{gap: space.sm}}>
      <View style={{flexDirection: 'row', alignItems: 'center'}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600', flex: 1}}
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
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            'Right-click or long-press a line in the subtitle list to explain it with AI or keep it as a note.',
          )}
        </Text>
      </If>
      <Each of={list()}>
        {note => (
          <View style={{flexDirection: 'row', alignItems: 'flex-start'}}>
            <View style={{flex: 1, gap: space.xs}}>
              <BaseButton
                accessibilityLabel={clock(note().at / 1000)}
                onPress={() => props.onSeek(note().at / 1000)}
                class="border-l-[3px] border-border rounded-(--radius) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
                style={{
                  flexDirection: 'row',
                  gap: space.sm,
                  paddingLeft: space.md,
                }}
              >
                <Text
                  class="text-primary font-mono"
                  style={{fontSize: type.body, fontVariant: ['tabular-nums']}}
                >
                  {clock(note().at / 1000)}
                </Text>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.body, flex: 1}}
                >
                  {note().quote}
                </Text>
              </BaseButton>
              <If when={note().body}>
                <Text
                  class="text-foreground select-text"
                  style={{fontSize: type.body}}
                >
                  {note().body}
                </Text>
              </If>
            </View>
            <Choice
              label={tr('More')}
              icon="dotsThreeVertical"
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
