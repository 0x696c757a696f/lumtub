// The collections Wander picks from
// (lib/ui/wander/wander_collections_page.dart).
import {saveExport} from '../app/save-export';
import {
  openUrl,
  Picker as FilePicker,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {
  type WanderAdded,
  type WanderCollections,
  type WanderPreview,
  Wander,
} from 'lumtub-native';
import {grown, isPhone} from '../app/form';
import {tr, trMessage, trn} from '../app/l10n';
import {FAVORITES, playlists} from '../app/playlists';
import {say} from '../app/say';
import {tv} from '../app/tv';
import {
  dismiss,
  Button,
  ErrorBanner,
  Icon,
  Modal,
  space,
  TextField,
  type,
} from '../ui';
import {PlainRow, PlainSwitch} from './setting-tiles';
import {Card, today} from './wander-cards';
import {changes, Heading, Small, WanderPage} from './wander-page';

const SUGGEST =
  'https://github.com/0x696c757a696f/lumtub/blob/main/wander/README.md';
/** The largest file read as a collection. */
const MAX_FILE = 1024 * 1024;
/** The narrowest column with the built-in collections side by side (`_OfficialGrid`). */
const TWO_COLUMNS = 680;
/** The width of what the page asks (Material adds 24 at each side). */
const ASK_WIDTH = 508;
/** The heights of the first card's buttons on a phone and elsewhere. */
const TALL = {phone: 46, plain: 42};

/** A collection's name and what it holds, turned on and off as a whole
 * (`SwitchListTile`). */
function Switched(props: {
  title: string;
  detail: string;
  enabled: boolean;
  /** Fills the card it is in, else inside one's margins. */
  card?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <PlainSwitch
      look="heading"
      pad={props.card ? CARD_PAD : FLUSH}
      title={props.title}
      subtitle={props.detail}
      checked={props.enabled}
      onChange={props.onChange}
    />
  );
}
/** The room round such a row; its switch keeps 4 points beside it. */
const CARD_PAD = {start: space.lg, end: space.lg + space.xs, y: space.sm};
const FLUSH = {start: 0, end: space.xs, y: space.sm};

/** Words of a card. */
function Quiet(props: {text: string}) {
  return (
    <Text
      class="text-muted-foreground"
      style={
        tv()
          ? {fontSize: type.title, lineHeight: 24}
          : {fontSize: type.body, lineHeight: 20}
      }
    >
      {props.text}
    </Text>
  );
}

const ROW_OF_BUTTONS = {
  flexDirection: 'row',
  flexWrap: 'wrap',
  gap: space.sm,
} as const;

/** What the page asks the user, one at a time. */
type Dialog =
  | {name: 'address'}
  | {name: 'share'}
  | {name: 'preview'; preview: WanderPreview}
  | {name: 'refused'; reason: string};

/** My collections (`_CollectionsPage`): the built-in collections and the
 * ones the user subscribed to or imported, each of which can be turned off,
 * updated or removed, and the favourites written out as one to share. */
export function CollectionsPage() {
  const view = signal<WanderCollections | undefined>(undefined);
  const dialog = signal<Dialog | undefined>(undefined);
  Wander.collections().then(view.set, error => say(trMessage(error)));
  /** Takes in the answer to a change, saying why when it was refused. */
  const show = (now: WanderCollections) => {
    view.set(now);
    changes.set(untracked(changes) + 1);
  };
  const taken = async (change: Promise<WanderCollections>) => {
    try {
      show(await change);
    } catch (error) {
      say(trMessage(error));
    }
  };
  const refreshed = async (ids: string[], done: string) => {
    try {
      const answer = await Wander.refresh(ids);
      show(answer.collections);
      say(answer.failed.length === 0 ? done : answer.failed.join('\n'));
    } catch (error) {
      say(trMessage(error));
    }
  };
  const look = async (preview: Promise<WanderPreview>) =>
    dialog.set({name: 'preview', preview: await preview});
  const importFile = async () => {
    let picked;
    try {
      picked = await FilePicker.pickFiles({
        filters: [{name: tr('Collection'), extensions: ['json']}],
        maxSize: MAX_FILE,
      });
    } catch {
      return say(tr('Could not open the file'));
    }
    const file = picked[0];
    if (!file) return;
    if (!file.file)
      return dialog.set({
        name: 'refused',
        reason: tr('The file is larger than 1 MB'),
      });
    await look(Wander.check(await file.file.text(), file.name));
  };
  const add = async (preview: WanderPreview) => {
    dialog.set(undefined);
    const now = view();
    const same = now?.sources.some(s => preview.url && s.url === preview.url);
    if (now && now.sources.length >= now.maxSources && !same)
      return say(
        tr(
          'You can add up to {0} collections; remove one first.',
          now.maxSources,
        ),
      );
    await taken(
      Wander.add(
        preview.text,
        preview.url,
        preview.origin,
        preview.etag,
        preview.lastModified,
      ),
    );
  };
  const share = async (title: string, author: string, about: string) => {
    dialog.set(undefined);
    const videos = playlists().find(l => l.id === FAVORITES)?.items ?? [];
    try {
      const made = await Wander.export(
        title,
        author,
        about,
        JSON.stringify(videos),
        today().replaceAll('-', ''),
      );
      const path = await saveExport(made);
      if (path) say(`${tr('Collection')}\n${path}`);
    } catch (error) {
      say(trMessage(error));
    }
  };
  const shareFavorites = () => {
    if (!playlists().find(l => l.id === FAVORITES)?.items.length)
      return say(tr('Add some favorites first'));
    dialog.set({name: 'share'});
  };

  const update = async (id: string) => {
    try {
      const answer = await Wander.refresh([id]);
      show(answer.collections);
      say(
        answer.failed.length === 0
          ? tr('Updated')
          : tr('Kept the last version: {0}', answer.failed.join('\n')),
      );
    } catch (error) {
      say(tr('Kept the last version: {0}', trMessage(error)));
    }
  };

  /** A collection the user added (`_SourceCard`). */
  const Source = (props: {source: WanderAdded}) => (
    <Card style={{padding: space.lg}}>
      <Switched
        title={props.source.title}
        detail={tr(
          '{0} videos · {1} · {2}',
          props.source.videos,
          props.source.author,
          props.source.place,
        )}
        enabled={props.source.enabled}
        onChange={on => void taken(Wander.enable(props.source.id, on))}
      />
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          columnGap: space.sm,
          rowGap: space.xs,
          paddingTop: space.xs,
        }}
      >
        <If when={props.source.url}>
          <Button
            label={tr('Update')}
            icon="arrowsClockwise"
            iconSize={16}
            onPress={() => void update(props.source.id)}
          />
        </If>
        <Button
          label={tr('Remove')}
          icon="trash"
          iconSize={16}
          variant="ghost"
          onPress={() => void taken(Wander.remove(props.source.id))}
        />
      </View>
      <If when={props.source.related.length > 0}>
        <View
          class="border-t border-border"
          style={{marginTop: space.md, paddingTop: space.md}}
        >
          <Text
            class="text-foreground"
            style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
          >
            {tr('This curator also recommends:')}
          </Text>
          <Each of={props.source.related}>
            {related => (
              <PlainRow
                look="dense"
                pad={{start: 0, end: 0, y: space.sm}}
                leading={<Icon name="link" size={18} tone="muted-foreground" />}
                title={related().title}
                subtitle={related().detail}
              >
                <Button
                  label={tr('Look')}
                  onPress={() => void look(Wander.look(related().url))}
                />
              </PlainRow>
            )}
          </Each>
        </View>
      </If>
    </Card>
  );

  /** What a collection is and the ways to get one
   * (`_CollectionsIntroCard`). */
  const intro = () => {
    const height = isPhone() ? TALL.phone : TALL.plain;
    return (
      <Card style={{padding: isPhone() ? space.lg : space.xl, gap: space.lg}}>
        <Quiet
          text={tr(
            'Anyone can make a collection: a small JSON file of videos and why they are worth watching, published on their own website or GitHub. Lumtub has no accounts and no server; you choose whose collections to follow.',
          )}
        />
        <View style={ROW_OF_BUTTONS}>
          <Button
            label={tr('Subscribe by address')}
            icon="link"
            variant="primary"
            height={height}
            content
            onPress={() => dialog.set({name: 'address'})}
          />
          <Button
            label={tr('Import a file')}
            icon="fileArrowUp"
            height={height}
            onPress={() => void importFile()}
          />
          <Button
            label={tr('Share my favorites as a collection')}
            icon="share"
            height={height}
            onPress={shareFavorites}
          />
        </View>
      </Card>
    );
  };

  /** The built-in collections, in two columns where they fit
   * (`_OfficialGrid`). */
  const builtIn = (now: WanderCollections, width: () => number) => {
    const two = () => !tv() && width() >= grown(TWO_COLUMNS);
    return (
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          gap: two() ? space.md : space.sm,
        }}
      >
        <Each of={now.builtIn} key={item => item.id}>
          {item => (
            <Card
              style={{
                width: two() ? (width() - space.md) / 2 : '100%',
                justifyContent: 'center',
                paddingVertical: space.xs,
              }}
            >
              <Switched
                card
                title={item().title}
                detail={tr('{0} videos · {1}', item().videos, item().author)}
                enabled={item().enabled}
                onChange={on => void taken(Wander.enable(item().id, on))}
              />
            </Card>
          )}
        </Each>
      </View>
    );
  };

  return (
    <>
      <WanderPage title={tr('My collections')}>
        {width => (
          <If when={view()}>
            {now => (
              <>
                {intro()}
                <If when={now().problems.length > 0}>
                  <View style={{paddingTop: space.lg}}>
                    <ErrorBanner text={now().problems.join('\n')} />
                  </View>
                </If>
                <Heading
                  mark={<Icon name="link" size={18} tone="primary" />}
                  title={tr('Added by you')}
                  subtitle={tr('Not reviewed by Lumtub')}
                />
                <If
                  when={now().sources.length > 0}
                  else={
                    <Card style={{padding: space.lg}}>
                      <Text
                        class="text-muted-foreground"
                        style={{fontSize: type.body, lineHeight: 20}}
                      >
                        {tr('None yet.')}
                      </Text>
                    </Card>
                  }
                >
                  <View style={{gap: space.md}}>
                    <Each of={now().sources} key={source => source.id}>
                      {source => <Source source={source()} />}
                    </Each>
                  </View>
                </If>
                <Heading
                  mark={<Icon name="sealCheck" size={18} tone="primary" />}
                  title={tr('Built into Lumtub')}
                  subtitle={tr(
                    'Chosen by people and reviewed in Lumtub’s GitHub repository',
                  )}
                />
                {builtIn(now(), width)}
                <View style={{...ROW_OF_BUTTONS, paddingTop: space.lg}}>
                  <Button
                    label={tr('Check GitHub for newer built-in collections')}
                    icon="arrowsClockwise"
                    onPress={() =>
                      void refreshed(
                        now().builtIn.map(b => b.id),
                        tr('The built-in collections are up to date'),
                      )
                    }
                  />
                  <Button
                    label={tr('Suggest a video for the built-in collections')}
                    icon="plusCircle"
                    variant="ghost"
                    onPress={() => openUrl(SUGGEST)}
                  />
                </View>
              </>
            )}
          </If>
        )}
      </WanderPage>
      <If when={dialog()?.name === 'address'}>
        <AddressDialog
          onDone={url => {
            dialog.set(undefined);
            if (url !== undefined) void look(Wander.look(url));
          }}
        />
      </If>
      <If when={dialog()?.name === 'share'}>
        <ShareDialog
          onDone={details => {
            if (details) void share(...details);
            else dialog.set(undefined);
          }}
        />
      </If>
      <Preview
        dialog={dialog()}
        onAdd={preview => void add(preview)}
        onClose={() => dialog.set(undefined)}
      />
    </>
  );
}

/** Asks for a collection's address (`_AddressDialog`); [onDone] gets it,
 * nothing when cancelled. */
function AddressDialog(props: {onDone: (url?: string) => void}) {
  const url = signal('');
  const done = (answer?: string) => dismiss(() => props.onDone(answer));
  return (
    <Modal
      open
      width={ASK_WIDTH}
      title={tr('Subscribe to a collection')}
      onClose={() => props.onDone()}
      actions={
        <>
          <Button label={tr('Cancel')} variant="ghost" onPress={() => done()} />
          <Button
            label={tr('Look')}
            variant="primary"
            onPress={() => done(url())}
          />
        </>
      }
    >
      <View style={{gap: space.sm}}>
        <TextField
          label={tr('Address')}
          placeholder="https://example.org/lumtub/collection.json"
          value={url()}
          onChange={url.set}
          onSubmit={() => done(url())}
          url
          autoFocus
        />
        <Small
          text={tr(
            'Only https addresses on the public internet, without a query.',
          )}
        />
      </View>
    </Modal>
  );
}

/** A paragraph of a dialog. */
function Said(props: {text: string; strong?: boolean}) {
  return (
    <Text
      class="text-popover-foreground"
      style={{
        fontSize: type.body,
        lineHeight: 20,
        fontWeight: props.strong ? '600' : undefined,
      }}
    >
      {props.text}
    </Text>
  );
}

/** What a collection holds before it is added, or why it cannot be. */
function Preview(props: {
  dialog: Dialog | undefined;
  onAdd: (preview: WanderPreview) => void;
  onClose: () => void;
}) {
  const shown = () => {
    const now = props.dialog;
    if (now?.name === 'refused') return {reason: now.reason};
    if (now?.name !== 'preview') return undefined;
    return now.preview.error
      ? {reason: now.preview.error}
      : {preview: now.preview};
  };
  return (
    <If when={shown()}>
      {item => (
        <If
          when={item().preview}
          else={
            <Modal
              open
              title={tr('This collection cannot be added')}
              onClose={props.onClose}
              actions={
                <Button
                  label={tr('OK')}
                  variant="primary"
                  onPress={() => dismiss(props.onClose)}
                />
              }
            >
              <Said text={item().reason!} />
            </Modal>
          }
        >
          {preview => (
            <Modal
              open
              width={ASK_WIDTH}
              title={preview().title}
              onClose={props.onClose}
              actions={
                <>
                  <Button
                    label={tr('Cancel')}
                    variant="ghost"
                    onPress={() => dismiss(props.onClose)}
                  />
                  <Button
                    label={tr('Add')}
                    variant="primary"
                    onPress={() => props.onAdd(preview())}
                  />
                </>
              }
            >
              <View style={{gap: space.md}}>
                <View style={{gap: space.sm}}>
                  <Said
                    text={tr(
                      'By {0} (as they call themselves)',
                      preview().author,
                    )}
                  />
                  <If when={preview().description}>
                    <Said text={preview().description} />
                  </If>
                </View>
                <Said
                  strong
                  text={trn(preview().videos, '{0} video', '{0} videos')}
                />
                <If when={preview().host}>
                  <Said
                    text={tr(
                      'From {0}. Each update asks this website, which sees your IP address. Videos still play from YouTube as usual.',
                      preview().host,
                    )}
                  />
                </If>
                <Small
                  text={tr(
                    'Lumtub has not reviewed it. Only add collections from people you trust.',
                  )}
                />
              </View>
            </Modal>
          )}
        </If>
      )}
    </If>
  );
}

/** Asks what to call the favourites shared as a collection
 * (`_ExportDialog`); [onDone] gets the title, name and words, nothing when
 * cancelled. */
function ShareDialog(props: {
  onDone: (details?: [string, string, string]) => void;
}) {
  const title = signal('');
  const author = signal('');
  const about = signal('');
  const ready = () => title().trim() !== '' && author().trim() !== '';
  return (
    <Modal
      open
      width={ASK_WIDTH}
      title={tr('Share my favorites as a collection')}
      onClose={() => props.onDone()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => dismiss(() => props.onDone())}
          />
          <Button
            label={tr('Save')}
            variant="primary"
            disabled={!ready()}
            onPress={() => props.onDone([title(), author(), about()])}
          />
        </>
      }
    >
      <View style={{gap: space.md}}>
        <TextField
          label={tr('Title')}
          value={title()}
          onChange={title.set}
          autoFocus
        />
        <TextField
          label={tr('Your name, as others will see it')}
          value={author()}
          onChange={author.set}
        />
        <TextField
          label={tr('A few words about it (optional)')}
          value={about()}
          onChange={about.set}
          lines={3}
        />
        <Small
          text={tr(
            'The file holds only the videos, their titles and what you write here: no history, account or device. Publish it anywhere, and others can subscribe to it.',
          )}
        />
      </View>
    </Modal>
  );
}
