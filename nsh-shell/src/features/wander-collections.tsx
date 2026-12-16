import {
  type JSX,
  openUrl,
  Picker as FilePicker,
  resource,
  Scroll,
  signal,
  Text,
  View,
} from 'nsh';
import {
  Languages,
  type WanderAdded,
  type WanderCollections,
  type WanderPool,
  type WanderPreview,
  Wander,
} from 'lumtub-native';
import {language, tr, trMessage} from '../app/l10n';
import {FAVORITES, playlists} from '../app/playlists';
import {say} from '../app/say';
import {
  Button,
  Icon,
  type IconName,
  Meter,
  Modal,
  OnOff,
  PageBar,
  Panel,
  Prompt,
  space,
  Spinner,
  TextField,
  type,
} from '../ui';
import {topicLabel, today} from './wander';

const SUGGEST =
  'https://github.com/0x696c757a696f/lumtub/blob/main/wander/README.md';
/** The largest file read as a collection. */
const MAX_FILE = 1024 * 1024;
/** The widest the pages read. */
const PAGE_WIDTH = 960;

/** The rule picks follow (`WanderMode`): its name and what it does. */
function modeRule(kind: string): string {
  switch (kind) {
    case 'pure':
      return `${tr('Pure chance')}: ${tr('Every video is equally likely at every pick, and one may come again.')}`;
    case 'free':
      return `${tr('Free wander')}: ${tr('Like Diverse wander, along the dimensions you choose, in your order. With none, every video is equally likely. Each video comes once per wander.')}`;
    default:
      return `${tr('Diverse wander')}: ${tr('First a language, every language equally likely; then a topic within it; then a channel; then a video. Each video comes once per wander.')}`;
  }
}

/** A page of Wander's: a way back and a scrolling column. */
function Page(props: {
  title: string;
  onBack: () => void;
  children?: JSX.Element;
}) {
  return (
    <View style={{flex: 1}}>
      <PageBar title={props.title} onBack={props.onBack} />
      <Scroll
        style={{flex: 1}}
        contentStyle={{
          paddingHorizontal: space.xl,
          paddingBottom: space.xxl,
          alignItems: 'center',
        }}
      >
        <View style={{width: '100%', maxWidth: PAGE_WIDTH, gap: space.md}}>
          {props.children}
        </View>
      </Scroll>
    </View>
  );
}

function Heading(props: {icon: IconName; title: string; subtitle: string}) {
  return (
    <View style={{gap: space.xs, paddingTop: space.lg}}>
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
        <Icon name={props.icon} size={18} tone="primary" />
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '700'}}
        >
          {props.title}
        </Text>
      </View>
      <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
        {props.subtitle}
      </Text>
    </View>
  );
}

/** A collection's name and what it holds, with a switch. */
function Switched(props: {
  title: string;
  detail: string;
  enabled: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
      <View style={{flex: 1, gap: space.xs}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600'}}
        >
          {props.title}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {props.detail}
        </Text>
      </View>
      <OnOff
        label={props.title}
        checked={props.enabled}
        onChange={props.onChange}
      />
    </View>
  );
}

/** What the page asks the user, one at a time. */
type Dialog =
  | {name: 'address'}
  | {name: 'share'}
  | {name: 'preview'; preview: WanderPreview}
  | {name: 'refused'; reason: string};

/** My collections (`_CollectionsPage`): the built-in collections and the
 * ones the user subscribed to or imported, each of which can be turned off,
 * updated or removed, and the favourites written out as one to share. */
export function CollectionsPage(props: {onBack: () => void}) {
  const view = signal<WanderCollections | undefined>(undefined);
  const dialog = signal<Dialog | undefined>(undefined);
  const loaded = resource(
    () => 'collections',
    async () => view.set(await Wander.collections().catch(() => undefined)),
  );
  /** Takes in the answer to a change, saying why when it was refused. */
  const taken = async (change: Promise<WanderCollections>) => {
    try {
      view.set(await change);
      return true;
    } catch (error) {
      say(trMessage(error));
      return false;
    }
  };
  const refreshed = async (ids: string[], done: string) => {
    try {
      const answer = await Wander.refresh(ids);
      view.set(answer.collections);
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
      const path = await Wander.export(
        title,
        author,
        about,
        JSON.stringify(videos),
        today().replaceAll('-', ''),
      );
      say(`${tr('Collection')}\n${path}`);
    } catch (error) {
      say(trMessage(error));
    }
  };
  const shareFavorites = () => {
    if (!playlists().find(l => l.id === FAVORITES)?.items.length)
      return say(tr('Add some favorites first'));
    dialog.set({name: 'share'});
  };

  const Source = (props: {source: WanderAdded}) => (
    <Panel>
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
      <View style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}>
        <If when={props.source.url}>
          <Button
            label={tr('Update')}
            icon="arrowsClockwise"
            size="sm"
            onPress={() =>
              void (async () => {
                try {
                  const answer = await Wander.refresh([props.source.id]);
                  view.set(answer.collections);
                  say(
                    answer.failed.length === 0
                      ? tr('Updated')
                      : tr(
                          'Kept the last version: {0}',
                          answer.failed.join('\n'),
                        ),
                  );
                } catch (error) {
                  say(tr('Kept the last version: {0}', trMessage(error)));
                }
              })()
            }
          />
        </If>
        <Button
          label={tr('Remove')}
          icon="trash"
          variant="ghost"
          size="sm"
          onPress={() => void taken(Wander.remove(props.source.id))}
        />
      </View>
      <If when={props.source.related.length > 0}>
        <View
          class="border-t border-border"
          style={{gap: space.sm, paddingTop: space.md}}
        >
          <Text
            class="text-foreground"
            style={{fontSize: type.body, fontWeight: '600'}}
          >
            {tr('This curator also recommends:')}
          </Text>
          <Each of={props.source.related}>
            {related => (
              <View
                style={{
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: space.sm,
                }}
              >
                <Icon name="link" size={18} tone="muted-foreground" />
                <View style={{flex: 1}}>
                  <Text class="text-foreground" style={{fontSize: type.body}}>
                    {related().title}
                  </Text>
                  <Text
                    class="text-muted-foreground"
                    style={{fontSize: type.caption}}
                  >
                    {related().detail}
                  </Text>
                </View>
                <Button
                  label={tr('Look')}
                  size="sm"
                  onPress={() => void look(Wander.look(related().url))}
                />
              </View>
            )}
          </Each>
        </View>
      </If>
    </Panel>
  );

  return (
    <Page title={tr('My collections')} onBack={props.onBack}>
      <If when={!loaded.loading()} else={<Spinner label={tr('Loading…')} />}>
        <If when={view()}>
          {now => (
            <>
              <Panel>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.body}}
                >
                  {tr(
                    'Anyone can make a collection: a small JSON file of videos and why they are worth watching, published on their own website or GitHub. Lumtub has no accounts and no server; you choose whose collections to follow.',
                  )}
                </Text>
                <View
                  style={{
                    flexDirection: 'row',
                    flexWrap: 'wrap',
                    gap: space.sm,
                  }}
                >
                  <Button
                    label={tr('Subscribe by address')}
                    icon="link"
                    variant="primary"
                    onPress={() => dialog.set({name: 'address'})}
                  />
                  <Button
                    label={tr('Import a file')}
                    icon="fileArrowUp"
                    onPress={() => void importFile()}
                  />
                  <Button
                    label={tr('Share my favorites as a collection')}
                    icon="share"
                    onPress={shareFavorites}
                  />
                </View>
              </Panel>
              <If when={now().problems.length > 0}>
                <Text
                  role="alert"
                  class="text-destructive"
                  style={{fontSize: type.body}}
                >
                  {now().problems.join('\n')}
                </Text>
              </If>
              <Heading
                icon="link"
                title={tr('Added by you')}
                subtitle={tr('Not reviewed by Lumtub')}
              />
              <If
                when={now().sources.length > 0}
                else={
                  <Panel>
                    <Text
                      class="text-muted-foreground"
                      style={{fontSize: type.body}}
                    >
                      {tr('None yet.')}
                    </Text>
                  </Panel>
                }
              >
                <Each of={now().sources}>
                  {source => <Source source={source()} />}
                </Each>
              </If>
              <Heading
                icon="sealCheck"
                title={tr('Built into Lumtub')}
                subtitle={tr(
                  'Chosen by people and reviewed in Lumtub’s GitHub repository',
                )}
              />
              <View
                style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}
              >
                <Each of={now().builtIn}>
                  {item => (
                    <Panel width={(PAGE_WIDTH - space.md) / 2}>
                      <Switched
                        title={item().title}
                        detail={tr(
                          '{0} videos · {1}',
                          item().videos,
                          item().author,
                        )}
                        enabled={item().enabled}
                        onChange={on =>
                          void taken(Wander.enable(item().id, on))
                        }
                      />
                    </Panel>
                  )}
                </Each>
              </View>
              <View
                style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.sm}}
              >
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
      </If>
      <If when={dialog()?.name === 'address'}>
        <Prompt
          title={tr('Subscribe to a collection')}
          label={tr('Address')}
          confirm={tr('Look')}
          help={() =>
            tr('Only https addresses on the public internet, without a query.')
          }
          onDone={url => {
            dialog.set(undefined);
            if (url != null) void look(Wander.look(url));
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
    </Page>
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
                  onPress={props.onClose}
                />
              }
            >
              <Text
                class="text-popover-foreground"
                style={{fontSize: type.body}}
              >
                {item().reason}
              </Text>
            </Modal>
          }
        >
          {preview => (
            <Modal
              open
              width={460}
              title={preview().title}
              onClose={props.onClose}
              actions={
                <>
                  <Button
                    label={tr('Cancel')}
                    variant="ghost"
                    onPress={props.onClose}
                  />
                  <Button
                    label={tr('Add')}
                    variant="primary"
                    onPress={() => props.onAdd(preview())}
                  />
                </>
              }
            >
              <View style={{gap: space.sm}}>
                <Text class="text-popover-foreground">
                  {tr('By {0} (as they call themselves)', preview().author)}
                </Text>
                <If when={preview().description}>
                  <Text class="text-popover-foreground">
                    {preview().description}
                  </Text>
                </If>
                <Text
                  class="text-popover-foreground"
                  style={{fontWeight: '600'}}
                >
                  {tr('{0} videos', preview().videos)}
                </Text>
                <If when={preview().host}>
                  <Text class="text-popover-foreground">
                    {tr(
                      'From {0}. Each update asks this website, which sees your IP address. Videos still play from YouTube as usual.',
                      preview().host,
                    )}
                  </Text>
                </If>
                <Text
                  class="text-muted-foreground"
                  style={{fontSize: type.caption}}
                >
                  {tr(
                    'Lumtub has not reviewed it. Only add collections from people you trust.',
                  )}
                </Text>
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
      width={460}
      title={tr('Share my favorites as a collection')}
      onClose={() => props.onDone()}
      actions={
        <>
          <Button
            label={tr('Cancel')}
            variant="ghost"
            onPress={() => props.onDone()}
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
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {tr(
            'The file holds only the videos, their titles and what you write here: no history, account or device. Publish it anywhere, and others can subscribe to it.',
          )}
        </Text>
      </View>
    </Modal>
  );
}

/** The wander page's choices, which the pool is worked out under. */
export interface PoolChoices {
  way: string;
  topic: string;
  language: string;
  source: string;
}

/** What a group of a dimension is called. */
function groupName(
  kind: string,
  key: string,
  collections: WanderCollections,
  languageNames: Map<string, string>,
): string {
  switch (kind) {
    case 'languages':
      return key === 'und' ? tr('Not known') : (languageNames.get(key) ?? key);
    case 'topics':
      return topicLabel(key);
    case 'regions':
      return key === 'ZZ' ? tr('Not known') : key;
    case 'decades':
      return key === 'unknown' ? tr('Not known') : key;
    case 'sources':
      return (
        collections.builtIn.find(b => b.id === key)?.title ??
        collections.sources.find(s => s.id === key)?.title ??
        key
      );
    default:
      return key === 'hot'
        ? tr('Popular of all time')
        : key === 'cold'
          ? tr('Little known')
          : tr('Everything else');
  }
}

/** The titles of the groups listed, by dimension. */
const GROUP_TITLES = (): Record<string, string> => ({
  languages: tr('Language'),
  topics: tr('Topic'),
  regions: tr('Region'),
  decades: tr('Decade'),
  sources: tr('Collection'),
  heats: tr('Popularity'),
});

/** Pool and rules (`_PoolPage`): what the pool holds and the exact chance
 * of each group at the next pick, all worked out on this device. */
export function PoolPage(props: {choices: PoolChoices; onBack: () => void}) {
  const pool = resource(
    () => 'pool',
    async (): Promise<
      {pool: WanderPool; collections: WanderCollections} | undefined
    > => {
      try {
        const [spread, collections] = await Promise.all([
          Wander.pool(
            props.choices.way,
            props.choices.topic,
            props.choices.language,
            props.choices.source,
            today(),
          ),
          Wander.collections(),
        ]);
        return {pool: spread, collections};
      } catch (error) {
        say(trMessage(error));
        return undefined;
      }
    },
  );
  const figures = (spread: WanderPool): [number, string][] => [
    [spread.videos, tr('Videos')],
    [spread.languages, tr('Languages')],
    [spread.channels, tr('Channels')],
    [spread.collections, tr('Collections')],
  ];
  const facts = (mode: string): [string, string][] => [
    [tr('Behaviour profile'), tr('None')],
    [tr('Paid placement'), tr('None')],
    [
      tr('Where picks are made'),
      tr('On this device, with the system’s secure random numbers'),
    ],
    [tr('Rule in use'), modeRule(mode)],
  ];
  return (
    <Page title={tr('Pool and rules')} onBack={props.onBack}>
      <If when={pool()} else={<Spinner label={tr('Loading…')} />}>
        {data => {
          const tags = data().pool.groups.find(g => g.kind === 'languages');
          const names = Languages.names(
            language(),
            tags?.shares.map(s => s.key) ?? [],
          );
          const languageNames = new Map(
            (tags?.shares ?? []).map((s, i) => [s.key, names[i] ?? s.key]),
          );
          return (
            <>
              <View
                style={{flexDirection: 'row', flexWrap: 'wrap', gap: space.md}}
              >
                <Each of={figures(data().pool)}>
                  {figure => (
                    <Panel width={168}>
                      <Text
                        class="text-foreground"
                        style={{
                          fontSize: type.heading,
                          fontWeight: '700',
                          fontVariant: ['tabular-nums'],
                        }}
                      >
                        {String(figure()[0])}
                      </Text>
                      <Text
                        class="text-muted-foreground"
                        style={{fontSize: type.caption}}
                      >
                        {figure()[1]}
                      </Text>
                    </Panel>
                  )}
                </Each>
              </View>
              <Panel>
                <Each of={facts(data().collections.mode)}>
                  {fact => (
                    <View style={{flexDirection: 'row', gap: space.lg}}>
                      <Text
                        class="text-foreground"
                        style={{
                          width: 200,
                          fontSize: type.body,
                          fontWeight: '600',
                        }}
                      >
                        {fact()[0]}
                      </Text>
                      <Text
                        class="text-muted-foreground"
                        style={{flex: 1, fontSize: type.body}}
                      >
                        {fact()[1]}
                      </Text>
                    </View>
                  )}
                </Each>
              </Panel>
              <Text
                role="header"
                class="text-foreground"
                style={{
                  fontSize: type.title,
                  fontWeight: '700',
                  paddingTop: space.lg,
                }}
              >
                {tr('Chance that the next video is in each group')}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption}}
              >
                {tr(
                  'Worked out exactly from the rule and the pool as filtered now.',
                )}
              </Text>
              <Each of={data().pool.groups}>
                {group => (
                  <Panel title={GROUP_TITLES()[group().kind]}>
                    <Each of={group().shares}>
                      {share => (
                        <View
                          style={{
                            flexDirection: 'row',
                            alignItems: 'center',
                            gap: space.md,
                          }}
                        >
                          <Text
                            class="text-foreground"
                            style={{
                              width: 176,
                              fontSize: type.body,
                              numberOfLines: 1,
                            }}
                          >
                            {groupName(
                              group().kind,
                              share().key,
                              data().collections,
                              languageNames,
                            )}
                          </Text>
                          <View style={{flex: 1}}>
                            <Meter value={share().chance} />
                          </View>
                          <Text
                            class="text-muted-foreground"
                            style={{
                              width: 136,
                              fontSize: type.caption,
                              textAlign: 'right',
                              fontVariant: ['tabular-nums'],
                            }}
                          >
                            {tr(
                              '{0}% · {1} videos',
                              (share().chance * 100).toFixed(1),
                              share().count,
                            )}
                          </Text>
                        </View>
                      )}
                    </Each>
                  </Panel>
                )}
              </Each>
            </>
          );
        }}
      </If>
    </Page>
  );
}
