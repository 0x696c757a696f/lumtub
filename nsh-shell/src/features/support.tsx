// Support development (lib/ui/pages/support_page.dart): GitHub Sponsors
// first, then crypto and other ways to help.
import {Clipboard, openUrl, Scroll, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {scrollKeys} from '../app/page-scroll';
import {say} from '../app/say';
import {
  smoothWheel,
  Button,
  Icon,
  type IconName,
  PageBar,
  Pressable,
  space,
  tint,
  type,
  displayWeight,
} from '../ui';
import {PlainRow} from './setting-tiles';

/** The pink of the sponsors' heart (GitHub's). */
export const HEART = '#ea4aaa';
/** The side of the patch the heart stands on, and its corner. */
const PATCH = 48;
const CORNER = 8;

export const SPONSORS = 'https://github.com/sponsors/0x696c757a696f';
export const REPOSITORY = 'https://github.com/0x696c757a696f/lumtub';
const AFDIAN = 'https://afdian.com/a/linmuqingfeng';
const KOFI = 'https://ko-fi.com/0x696c757a696f';

interface Address {
  label: string;
  networks: string;
  address: string;
}

const EVM: Address[] = [
  {
    label: 'ETH · USDC · USDT',
    networks: 'Ethereum, Arbitrum, Base, Optimism, Polygon, BNB Chain',
    address: '0x619FeeF5986b9ed8E75D7CFD67AdB575355b9F80',
  },
];
const BITCOIN: Address[] = [
  {
    label: 'Taproot',
    networks: 'bc1p…',
    address: 'bc1p7jf7pzep76cld4pd6xmtfjckpn6qamdqc2rhjus64re2cvuc72sqdwszqc',
  },
  {
    label: 'Native SegWit',
    networks: 'bc1q…',
    address: 'bc1q4rp3ag5lmnyy8eqwjm9s4xx62uulfr6n43ycvc',
  },
  {
    label: 'Nested SegWit',
    networks: '3…',
    address: '3Lu1yzQYfNZLpvh2dt6T6NuRbtwQkJHmT6',
  },
  {
    label: 'Legacy',
    networks: '1…',
    address: '123mpbi91xQitVkh9oosY4VczFqJB9kjDQ',
  },
];
const STABLECOINS: Address[] = [
  {
    label: 'USDT',
    networks: 'Tron (TRC-20)',
    address: 'TBHXcP2ReM5sqpRDTyrL1UWtcSmYeyrmnB',
  },
  {
    label: 'USDT',
    networks: 'Solana (SPL)',
    address: '4s6uaauKCgwSNVzb5Lq1kxUe9dpm8V64D6FPw7hTwrQ6',
  },
];

const copy = (address: string) => {
  void Clipboard.writeText(address);
  say(tr('Address copied'));
};

function Heading(props: {text: string; icon: IconName}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingHorizontal: space.xs,
        paddingBottom: space.md,
      }}
    >
      <Icon name={props.icon} size={20} tone="primary" />
      <Text
        role="header"
        class="text-foreground"
        style={{fontSize: type.title, lineHeight: 24, fontWeight: '600'}}
      >
        {props.text}
      </Text>
    </View>
  );
}

function AddressRow(props: {address: Address}) {
  return (
    <Pressable
      look="band"
      accessibilityLabel={`${tr('Copy address')}: ${props.address.label}, ${props.address.networks}`}
      onPress={() => copy(props.address.address)}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        paddingVertical: space.sm,
        paddingStart: space.lg,
        paddingEnd: space.sm,
      }}
    >
      <View style={{flex: 1, gap: space.xs}}>
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            alignItems: 'center',
            columnGap: space.sm,
          }}
        >
          <Text
            class="text-foreground"
            style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
          >
            {props.address.label}
          </Text>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, lineHeight: 17}}
          >
            {props.address.networks}
          </Text>
        </View>
        <Text
          class="text-muted-foreground select-text"
          style={{
            fontSize: type.caption,
            lineHeight: 16,
            fontFamily: 'monospace',
          }}
        >
          {props.address.address}
        </Text>
      </View>
      <View
        importantForAccessibility="no-hide-descendants"
        style={{width: 40, alignItems: 'center'}}
      >
        <Icon name="copySimple" size={20} tone="muted-foreground" />
      </View>
    </Pressable>
  );
}

function Group(props: {title: string; addresses: Address[]; note?: string}) {
  return (
    <View
      class="bg-low border border-border"
      style={{
        borderRadius: CORNER,
        paddingVertical: space.sm,
        marginBottom: space.md,
        overflow: 'hidden',
      }}
    >
      <View
        style={{
          gap: 2,
          paddingHorizontal: space.lg,
          paddingTop: space.xs,
          paddingBottom: props.note ? space.xs : 2,
        }}
      >
        <Text
          class="text-foreground"
          style={{fontSize: type.body, lineHeight: 20, fontWeight: '600'}}
        >
          {props.title}
        </Text>
        <If when={props.note}>
          {note => (
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption, lineHeight: 17}}
            >
              {note()}
            </Text>
          )}
        </If>
      </View>
      <Each of={props.addresses}>{a => <AddressRow address={a()} />}</Each>
    </View>
  );
}

function Way(props: {
  icon: IconName;
  title: string;
  subtitle: string;
  url: string;
}) {
  return (
    <PlainRow
      look="loose"
      leading={<Icon name={props.icon} size={24} tone="primary" />}
      title={props.title}
      subtitle={props.subtitle}
      onPress={() => void openUrl(props.url)}
    >
      <Icon name="arrowSquareOut" size={18} tone="muted-foreground" />
    </PlainRow>
  );
}

/** What a donation pays for, and the sites that take one. */
function Hero() {
  return (
    <View
      style={{
        gap: space.lg,
        padding: space.xl,
        borderRadius: CORNER,
        marginBottom: space.xl,
        backgroundImage: `linear-gradient(to bottom right, ${tint('primary-wash')}, ${tint('selected')})`,
      }}
    >
      <View style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}>
        <View
          style={{
            width: PATCH,
            height: PATCH,
            borderRadius: CORNER,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundColor: HEART,
          }}
        >
          <Icon name="heart" fill size={26} tone="on-video" />
        </View>
        <Text
          role="header"
          class="text-foreground font-display"
          style={{
            flex: 1,
            fontSize: type.heading,
            lineHeight: 32,
            fontWeight: displayWeight('600'),
          }}
        >
          {tr('Support Lumtub')}
        </Text>
      </View>
      <Text
        class="text-foreground"
        style={{fontSize: type.title, lineHeight: 24}}
      >
        {tr(
          'Lumtub is free and open source, with no ads and no data collection. Sponsoring keeps it updated: more development time, test devices and a code-signing certificate.',
        )}
      </Text>
      <View
        style={{
          flexDirection: 'row',
          flexWrap: 'wrap',
          alignItems: 'center',
          columnGap: space.md,
          rowGap: 10,
        }}
      >
        <Button
          label={tr('Sponsor on GitHub')}
          icon="heart"
          variant="sponsor"
          onPress={() => void openUrl(SPONSORS)}
        />
        <Button
          label="爱发电 Afdian"
          icon="heart"
          onPress={() => void openUrl(AFDIAN)}
        />
        <Button label="Ko-fi" icon="heart" onPress={() => void openUrl(KOFI)} />
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, lineHeight: 20}}
        >
          {tr('Monthly or one-time, any amount')}
        </Text>
      </View>
    </View>
  );
}

/** What a transfer to the wrong chain costs. */
function ChainWarning() {
  return (
    <View
      class="bg-danger-wash/55"
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingHorizontal: space.md,
        paddingVertical: space.sm,
        borderRadius: CORNER,
        marginBottom: space.md,
      }}
    >
      <Icon name="warning" size={20} tone="danger-wash-foreground" />
      <Text
        class="text-danger-wash-foreground"
        style={{flex: 1, fontSize: type.body, lineHeight: 20}}
      >
        {tr(
          'Before sending, check that the coin and network match the address. Funds sent on the wrong chain cannot be recovered.',
        )}
      </Text>
    </View>
  );
}

export function SupportPage() {
  return (
    <View style={{flex: 1}}>
      <PageBar title={tr('Support development')} />
      <Scroll
        smoothWheel={smoothWheel()}
        style={{flex: 1}}
        contentStyle={{
          paddingHorizontal: space.lg,
          paddingTop: space.sm,
          paddingBottom: 40,
          maxWidth: 720,
          width: '100%',
          alignSelf: 'center',
        }}
        {...scrollKeys()}
      >
        <Hero />
        <Heading text={tr('Cryptocurrency')} icon="currencyBtc" />
        <ChainWarning />
        <Group
          title={tr('Ethereum and EVM chains')}
          addresses={EVM}
          note={tr('The same address receives on every EVM chain')}
        />
        <Group
          title={tr('Bitcoin')}
          addresses={BITCOIN}
          note={tr('Use any of the four, whichever your wallet supports')}
        />
        <Group title={tr('Stablecoins')} addresses={STABLECOINS} />
        <View style={{height: space.lg}} />
        <Heading text={tr('Other ways to help')} icon="handHeart" />
        <View style={{marginStart: -space.sm, marginEnd: -space.lg}}>
          <Way
            icon="star"
            title={tr('Star it on GitHub')}
            subtitle={tr('Helps more people find Lumtub')}
            url={REPOSITORY}
          />
          <Way
            icon="bug"
            title={tr('Report a bug or suggest an idea')}
            subtitle={tr('Diagnostics and the error log help most')}
            url={`${REPOSITORY}/issues`}
          />
          <Way
            icon="translate"
            title={tr('Help translate')}
            subtitle={tr('Translate Lumtub into your language on Weblate')}
            url="https://hosted.weblate.org/engage/lumtub/"
          />
        </View>
      </Scroll>
    </View>
  );
}
