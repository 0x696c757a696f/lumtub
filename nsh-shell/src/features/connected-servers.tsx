// The servers Lumtub connects to and what each learns
// (`openPrivacyConnections`): whatever can be turned off can be turned off
// here.
import {Network} from 'lumtub-native';
import {Text} from 'nsh';
import {account} from '../app/account';
import {tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {
  autoCheckUpdates,
  autoUpdateApp,
  deArrowThumbnails,
  deArrowTitles,
  dnsCustomUrl,
  dnsServer,
  PLAYBACK_SOURCES,
  playbackSource,
  searchSuggestions,
  showDislikes,
  sponsorBlock,
  useSwitch,
} from '../app/preferences';
import {Icon, type IconName, type} from '../ui';
import {type Entry, headerEntry, tipEntry} from './setting-section';
import {PlainRow, PlainSwitch} from './setting-tiles';
import {translationServiceName} from './translation-settings';

interface Server {
  icon: IconName;
  title: string;
  hosts: () => string;
  detail: string;
}

/** The hosts, and under them what they learn. */
const words = (server: Server) => `${server.hosts()}\n${server.detail}`;

/** A server with [state] beside it, and what a press opens. */
const told = (
  server: Server,
  state: () => string,
  onPress?: () => void,
): Entry => ({
  title: server.title,
  row: () => (
    <PlainRow
      top
      leading={<Icon name={server.icon} size={24} tone="muted-foreground" />}
      title={server.title}
      subtitle={words(server)}
      onPress={onPress}
    >
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.body, lineHeight: 20}}
      >
        {state()}
      </Text>
    </PlainRow>
  ),
});

/** A server only asked while [on]. */
const switched = (
  server: Server,
  on: () => boolean,
  onChange: (on: boolean) => void,
): Entry => ({
  title: server.title,
  row: () => (
    <PlainSwitch
      top
      leading={<Icon name={server.icon} size={24} tone="muted-foreground" />}
      title={server.title}
      subtitle={words(server)}
      checked={on()}
      onChange={onChange}
    />
  ),
});

export function serverEntries(): Entry[] {
  const relay = () =>
    PLAYBACK_SOURCES.find(p => p.id === playbackSource() && p.id !== 'youtube');
  // The address asked; none when off or a custom one that is not an address.
  const dns = () =>
    dnsServer() === ''
      ? null
      : Network.dnsAddress(
          dnsServer() === 'custom' ? dnsCustomUrl() : dnsServer(),
        );
  const signedIn = (on: boolean) => (on ? tr('Signed in') : tr('Signed out'));
  return [
    tipEntry(() =>
      tr(
        'Lumtub has no analytics, telemetry or crash reporting, and never uploads watch history, cookies or account data. These are all the servers it connects to; with a proxy on, all go through it.',
      ),
    ),
    headerEntry(tr('Required')),
    told(
      {
        icon: 'monitorPlay',
        title: 'YouTube',
        hosts: () =>
          'www.youtube.com · *.googlevideo.com · i.ytimg.com · jnn-pa.googleapis.com',
        detail: tr(
          'Search, lists, playback and thumbnails. YouTube sees your IP and what you watch, as in a browser',
        ),
      },
      () => tr('Required'),
    ),
    headerEntry(tr('Can be turned off')),
    switched(
      {
        icon: 'listMagnifyingGlass',
        title: tr('YouTube search suggestions'),
        hosts: () => 'suggestqueries-clients6.youtube.com',
        detail: tr(
          'While you type in the search box, the text so far is sent to YouTube for suggestions',
        ),
      },
      searchSuggestions,
      on => useSwitch(searchSuggestions, on),
    ),
    switched(
      {
        icon: 'arrowLineDown',
        title: tr('Update checks'),
        hosts: () => 'api.github.com · github.com',
        detail: tr(
          'Checks for and downloads new versions of Lumtub, libmpv, yt-dlp and other components; GitHub sees only your IP',
        ),
      },
      autoCheckUpdates,
      on => {
        if (!on) autoUpdateApp.set(false);
        useSwitch(autoCheckUpdates, on);
      },
    ),
    switched(
      {
        icon: 'fastForward',
        title: tr('SponsorBlock'),
        hosts: () => 'sponsor.ajay.app',
        detail: tr(
          "Sponsor segments are looked up by a prefix of the video ID's hash, so the server doesn't learn which video",
        ),
      },
      sponsorBlock,
      on => useSwitch(sponsorBlock, on),
    ),
    switched(
      {
        icon: 'textT',
        title: 'DeArrow',
        hosts: () => 'sponsor.ajay.app · dearrow-thumb.ajay.app',
        detail: tr(
          "Replaces clickbait with community titles and thumbnails; titles are looked up by a prefix of the video ID's hash, replacement thumbnails are downloaded by video ID",
        ),
      },
      () => deArrowTitles() || deArrowThumbnails(),
      on => {
        deArrowTitles.set(on);
        useSwitch(deArrowThumbnails, on);
      },
    ),
    switched(
      {
        icon: 'thumbsDown',
        title: 'Return YouTube Dislike',
        hosts: () => 'returnyoutubedislikeapi.com',
        detail: tr(
          'Shows estimated dislikes on the watch page; sends it the ID of the video you watch',
        ),
      },
      showDislikes,
      on => useSwitch(showDislikes, on),
    ),
    told(
      {
        icon: 'translate',
        title: tr('Translation'),
        hosts: translationServiceName,
        detail: tr(
          'Text is sent to the chosen service only when you click Translate, turn on subtitle translation or use AI summary',
        ),
      },
      () => tr('When pressed'),
      () =>
        navigate({name: 'settings', category: 'privacy', sub: 'translation'}),
    ),
    told(
      {
        icon: 'graph',
        title: tr('Piped / Invidious'),
        hosts: () => tr(relay()?.name ?? 'Not in use'),
        detail: tr(
          'Fetch videos from YouTube for you; they learn which video you watch. Also tried briefly when YouTube answers 429',
        ),
      },
      () => (relay() ? tr('In use') : tr('Fallback only')),
    ),
    told(
      {
        icon: 'hardDrives',
        title: tr('Encrypted DNS'),
        hosts: () => dns() ?? tr('Not in use'),
        detail: tr(
          'Looks up host names on a direct connection; the DNS server learns which sites you visit, not what you do there',
        ),
      },
      () => (dns() ? tr('In use') : tr('Off')),
    ),
    told(
      {
        icon: 'userCircle',
        title: tr('Google account'),
        hosts: () =>
          'accounts.google.com · oauth2.googleapis.com · www.googleapis.com',
        detail: tr(
          'Only after signing in, to sync subscriptions, playlists, likes and comments',
        ),
      },
      () => signedIn(account().googleState === 'signedIn'),
    ),
    told(
      {
        icon: 'globe',
        title: tr('Browser sign-in'),
        hosts: () => 'www.youtube.com/youtubei',
        detail: tr(
          'Only after signing in: your YouTube pages, likes, comments, subscriptions and playlists, requested as the YouTube website',
        ),
      },
      () => signedIn(account().webSignedIn),
    ),
  ];
}
