import {Clipboard, openUrl, Scroll, Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {Button, Icon, type IconName, PageBar, space, type} from '../ui';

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

function Heading(props: {text: string; icon: IconName}) {
  return (
    <View
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: space.sm,
        paddingTop: space.lg,
      }}
    >
      <Icon name={props.icon} size={20} tone="primary" />
      <Text
        role="header"
        class="text-foreground"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {props.text}
      </Text>
    </View>
  );
}

function Group(props: {title: string; addresses: Address[]; note?: string}) {
  return (
    <View class="bg-card border border-border rounded-(--radius-lg)">
      <View style={{padding: space.md, gap: 2}}>
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '600'}}
        >
          {props.title}
        </Text>
        <If when={props.note}>
          {note => (
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {note()}
            </Text>
          )}
        </If>
      </View>
      <Each of={props.addresses}>
        {a => (
          <View
            class="border-t border-border"
            style={{
              flexDirection: 'row',
              alignItems: 'center',
              padding: space.md,
              gap: space.sm,
            }}
          >
            <View style={{flex: 1, gap: 2}}>
              <Text class="text-foreground" style={{fontSize: type.body}}>
                {`${a().label} · ${a().networks}`}
              </Text>
              <Text
                class="text-muted-foreground"
                style={{fontSize: type.caption, fontFamily: 'monospace'}}
              >
                {a().address}
              </Text>
            </View>
            <Button
              label={tr('Copy address')}
              icon="copy"
              iconOnly
              variant="ghost"
              onPress={() => void Clipboard.writeText(a().address)}
            />
          </View>
        )}
      </Each>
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
    <View style={{gap: 2}}>
      <Button
        label={props.title}
        icon={props.icon}
        variant="ghost"
        onPress={() => void openUrl(props.url)}
      />
      <Text
        class="text-muted-foreground"
        style={{fontSize: type.caption, paddingLeft: space.sm}}
      >
        {props.subtitle}
      </Text>
    </View>
  );
}

/** 关于 › 支持开发 (lib/ui/pages/support_page.dart): GitHub Sponsors first,
 * then crypto and other ways to help. */
export function SupportPage() {
  return (
    <View style={{flex: 1}}>
      <PageBar title={tr('Support development')} />
      <Scroll
        style={{flex: 1}}
        contentStyle={{
          paddingHorizontal: space.lg,
          paddingBottom: 40,
          gap: space.md,
          maxWidth: 720,
          width: '100%',
          alignSelf: 'center',
        }}
      >
        <View
          class="bg-muted rounded-(--radius-lg)"
          style={{padding: space.xl, gap: space.md}}
        >
          <View
            style={{flexDirection: 'row', alignItems: 'center', gap: space.md}}
          >
            <Icon name="heart" size={28} tone="primary" />
            <Text
              role="header"
              class="text-foreground"
              style={{fontSize: type.title, fontWeight: '600'}}
            >
              {tr('Support Lumtub')}
            </Text>
          </View>
          <Text class="text-foreground" style={{fontSize: type.body}}>
            {tr(
              'Lumtub is free and open source, with no ads and no data collection. Sponsoring keeps it updated: more development time, test devices and a code-signing certificate.',
            )}
          </Text>
          <View
            style={{
              flexDirection: 'row',
              flexWrap: 'wrap',
              alignItems: 'center',
              gap: space.sm,
            }}
          >
            <Button
              label={tr('Sponsor on GitHub')}
              icon="heart"
              variant="primary"
              onPress={() => void openUrl(SPONSORS)}
            />
            <Button
              label="爱发电 Afdian"
              icon="heart"
              onPress={() => void openUrl(AFDIAN)}
            />
            <Button
              label="Ko-fi"
              icon="heart"
              onPress={() => void openUrl(KOFI)}
            />
            <Text
              class="text-muted-foreground"
              style={{fontSize: type.caption}}
            >
              {tr('Monthly or one-time, any amount')}
            </Text>
          </View>
        </View>
        <Heading text={tr('Cryptocurrency')} icon="currencyBtc" />
        <View
          class="bg-destructive/10 rounded-(--radius)"
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            gap: space.sm,
            padding: space.md,
          }}
        >
          <Icon name="warning" size={20} tone="destructive" />
          <Text class="text-foreground" style={{flex: 1, fontSize: type.body}}>
            {tr(
              'Before sending, check that the coin and network match the address. Funds sent on the wrong chain cannot be recovered.',
            )}
          </Text>
        </View>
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
        <Heading text={tr('Other ways to help')} icon="handHeart" />
        <View style={{alignItems: 'flex-start', gap: space.xs}}>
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
