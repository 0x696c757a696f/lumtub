// Import of known words (lib/ui/learning/known_import.dart): words the learner already
// knows, from an Anki deck they studied or a word list, so the subtitles stop
// marking them and a video's difficulty counts them. Only words come in.
import {type JSX, Picker, resource, signal, Text, View} from 'nsh';
import {KnownImport, Reviews} from 'lumtub-native';
import {touchFirst} from '../app/form';
import {tr, trMessage} from '../app/l10n';
import {tv} from '../app/tv';
import {learningState, refreshLearning} from '../app/learning';
import {askLearning} from '../app/learning-buy';
import {say} from '../app/say';
import {
  dismiss,
  Button,
  Chips,
  Choice,
  Modal,
  OnOff,
  space,
  Spinner,
  type,
} from '../ui';
import {packName} from './learning-settings';

/** The largest word list taken, in bytes. */
const MAX_LIST = 32 << 20;

/** Asks for a word list file and returns its text; none when cancelled,
 * or when it was too large or could not be read, which is said. */
export async function pickWordList(): Promise<string | undefined> {
  let picked;
  try {
    picked = await Picker.pickFiles({
      filters: [{name: tr('Word list'), extensions: ['txt', 'csv', 'tsv']}],
      maxSize: MAX_LIST,
    });
  } catch {
    return void say(tr('Could not open the file'));
  }
  const file = picked[0];
  if (!file) return undefined;
  if (file.status === 'tooLarge' || !file.file)
    return void say(
      tr(
        'That file is too large for a word list (over {0} MB)',
        MAX_LIST >> 20,
      ),
    );
  return file.file.text().catch(() => void say(tr('Could not open the file')));
}

/** The language most words in the book are in, else English. */
function likelyLanguage(): string {
  const counts = new Map<string, number>();
  for (const w of Reviews.book().slice(0, 200))
    counts.set(w.language, (counts.get(w.language) ?? 0) + 1);
  const packs = learningState().packs.map(p => p.language);
  return (
    [...counts]
      .filter(([l]) => packs.includes(l))
      .sort((a, b) => b[1] - a[1])[0]?.[0] ?? 'en'
  );
}

/** Brings known words in from Anki or a word list (`_KnownImportDialog`). */
export function KnownImportDialog() {
  // Anki cannot run on a phone or a TV.
  const noAnki = touchFirst || tv();
  const source = signal<'anki' | 'file'>(noAnki ? 'file' : 'anki');
  const language = signal(likelyLanguage());
  const deck = signal('');
  const field = signal('');
  const mature = signal(false);
  const busy = signal(false);
  const error = signal('');
  const imported = signal(KnownImport.imported());
  const decks = resource(
    () => (source() === 'anki' ? 0 : -1),
    async on => {
      if (on < 0) return [];
      error.set('');
      try {
        const names = await KnownImport.decks();
        deck.set(names.find(d => d !== 'Lumtub') ?? names[0] ?? '');
        return names;
      } catch (e) {
        error.set(trMessage(e));
        return [];
      }
    },
  );
  const fields = resource(
    () => deck(),
    async name => {
      if (!name) return [];
      try {
        const names = await KnownImport.fields(name);
        field.set(names[0] ?? '');
        return names;
      } catch (e) {
        error.set(trMessage(e));
        return [];
      }
    },
  );
  const finish = (read: number, added: number) => {
    refreshLearning();
    askLearning();
    say(tr('{0} words marked as known ({1} read)', added, read));
  };
  const run = async () => {
    busy.set(true);
    error.set('');
    try {
      if (source() === 'anki') {
        if (!deck()) return;
        const done = await KnownImport.fromAnki(
          deck(),
          field(),
          mature(),
          language(),
        );
        return finish(done.read, done.added);
      }
      const text = await pickWordList();
      if (text === undefined) return;
      const done = await KnownImport.fromList(text, language());
      finish(done.read, done.added);
    } catch (e) {
      error.set(trMessage(e));
    } finally {
      busy.set(false);
    }
  };
  const anki = () => source() === 'anki';
  const ready = () => !busy() && (!anki() || (deck() !== '' && error() === ''));
  const row = (label: string, body: JSX.Element) => (
    <View style={{gap: space.xs}}>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {label}
      </Text>
      {body}
    </View>
  );
  return (
    <Modal
      as="panel"
      open
      title={tr('Import known words')}
      width={508}
      onClose={() => askLearning()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => askLearning())}
          />
          <Button
            label={anki() ? tr('Import') : tr('Choose a file…')}
            variant="primary"
            busy={busy()}
            disabled={!ready()}
            onPress={() => void run()}
          />
        </>
      }
    >
      <View style={{gap: space.md}}>
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.caption, lineHeight: 19}}
        >
          {tr(
            'Words you know lose their reading above the subtitles and count toward how hard a video is. Only the words are read; nothing is sent anywhere.',
          )}
        </Text>
        {row(
          tr('Language'),
          <Choice
            sheet
            label={tr('Language')}
            items={learningState().packs.map(p => ({
              value: p.language,
              title: packName(p.language),
            }))}
            value={language()}
            onChange={l => language.set(l)}
          />,
        )}
        <If when={!noAnki}>
          <Chips
            items={['anki', 'file'] as const}
            label={id =>
              id === 'anki' ? tr('From Anki') : tr('From a word list')
            }
            selected={id => source() === id}
            onPick={id => (error.set(''), source.set(id))}
          />
        </If>
        <If
          when={anki()}
          else={
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, lineHeight: 19}}
            >
              {tr(
                'A text or CSV file with one word a line, or the first column a word, such as Anki’s “Notes in Plain Text” export.',
              )}
            </Text>
          }
        >
          <If when={!decks.loading()} else={<Spinner label={tr('Loading…')} />}>
            <If when={(decks() ?? []).length > 0}>
              {row(
                tr('Deck'),
                <Choice
                  sheet
                  label={tr('Deck')}
                  items={(decks() ?? []).map(d => ({value: d, title: d}))}
                  value={deck()}
                  onChange={d => deck.set(d)}
                />,
              )}
              {row(
                tr('Field with the word'),
                <Choice
                  sheet
                  label={tr('Field with the word')}
                  items={(fields() ?? []).map(f => ({value: f, title: f}))}
                  value={field()}
                  onChange={f => field.set(f)}
                />,
              )}
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.md,
                }}
              >
                <OnOff
                  label={tr('Only mature cards')}
                  checked={mature()}
                  onChange={on => mature.set(on)}
                />
                <View style={{flex: 1}}>
                  <Text class="text-foreground" style={{fontSize: type.body}}>
                    {tr('Only mature cards')}
                  </Text>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.caption}}
                  >
                    {tr(
                      'Cards shown at least three weeks apart; otherwise every card already studied',
                    )}
                  </Text>
                </View>
              </View>
            </If>
          </If>
        </If>
        <If when={error()}>
          <Text
            role="alert"
            class="text-destructive"
            style={{fontSize: type.caption}}
          >
            {error()}
          </Text>
        </If>
        <If when={imported() > 0}>
          <Button
            label={tr('Remove the {0} imported words', imported())}
            icon="trash"
            variant="ghost"
            onPress={() => {
              const count = imported();
              KnownImport.forget();
              imported.set(0);
              refreshLearning();
              say(tr('{0} imported words removed', count));
            }}
          />
        </If>
      </View>
    </Modal>
  );
}
