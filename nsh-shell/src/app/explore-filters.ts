// The Explore page's Region and Language filters, kept across runs as the
// Flutter app keeps them (lib/explore_filters.dart `ExploreRegion` and
// `ExploreLanguage`, `exploreRegion` and `exploreLanguage`).
import {signal, Storage} from 'nsh';

/** A country whose videos explore ranks: YouTube's `gl` for it. */
export interface ExploreRegion {
  /** Its name in English. */
  label: string;
  gl: string;
}

/** Where explore's videos are popular, "All regions" first. */
export const REGIONS: ExploreRegion[] = [
  {label: 'All regions', gl: ''},
  {label: 'Mainland China', gl: 'CN'},
  {label: 'Taiwan', gl: 'TW'},
  {label: 'Hong Kong', gl: 'HK'},
  {label: 'Japan', gl: 'JP'},
  {label: 'South Korea', gl: 'KR'},
  {label: 'Singapore', gl: 'SG'},
  {label: 'Malaysia', gl: 'MY'},
  {label: 'Thailand', gl: 'TH'},
  {label: 'Vietnam', gl: 'VN'},
  {label: 'Indonesia', gl: 'ID'},
  {label: 'Philippines', gl: 'PH'},
  {label: 'Cambodia', gl: 'KH'},
  {label: 'Laos', gl: 'LA'},
  {label: 'India', gl: 'IN'},
  {label: 'Pakistan', gl: 'PK'},
  {label: 'Bangladesh', gl: 'BD'},
  {label: 'Sri Lanka', gl: 'LK'},
  {label: 'Nepal', gl: 'NP'},
  {label: 'Kazakhstan', gl: 'KZ'},
  {label: 'Türkiye', gl: 'TR'},
  {label: 'Israel', gl: 'IL'},
  {label: 'Saudi Arabia', gl: 'SA'},
  {label: 'United Arab Emirates', gl: 'AE'},
  {label: 'Qatar', gl: 'QA'},
  {label: 'Kuwait', gl: 'KW'},
  {label: 'Bahrain', gl: 'BH'},
  {label: 'Oman', gl: 'OM'},
  {label: 'Jordan', gl: 'JO'},
  {label: 'Lebanon', gl: 'LB'},
  {label: 'Iraq', gl: 'IQ'},
  {label: 'Yemen', gl: 'YE'},
  {label: 'United Kingdom', gl: 'GB'},
  {label: 'Ireland', gl: 'IE'},
  {label: 'France', gl: 'FR'},
  {label: 'Germany', gl: 'DE'},
  {label: 'Austria', gl: 'AT'},
  {label: 'Switzerland', gl: 'CH'},
  {label: 'Netherlands', gl: 'NL'},
  {label: 'Belgium', gl: 'BE'},
  {label: 'Luxembourg', gl: 'LU'},
  {label: 'Spain', gl: 'ES'},
  {label: 'Portugal', gl: 'PT'},
  {label: 'Italy', gl: 'IT'},
  {label: 'Malta', gl: 'MT'},
  {label: 'Greece', gl: 'GR'},
  {label: 'Cyprus', gl: 'CY'},
  {label: 'Sweden', gl: 'SE'},
  {label: 'Norway', gl: 'NO'},
  {label: 'Denmark', gl: 'DK'},
  {label: 'Finland', gl: 'FI'},
  {label: 'Iceland', gl: 'IS'},
  {label: 'Poland', gl: 'PL'},
  {label: 'Czechia', gl: 'CZ'},
  {label: 'Slovakia', gl: 'SK'},
  {label: 'Hungary', gl: 'HU'},
  {label: 'Romania', gl: 'RO'},
  {label: 'Bulgaria', gl: 'BG'},
  {label: 'Croatia', gl: 'HR'},
  {label: 'Slovenia', gl: 'SI'},
  {label: 'Serbia', gl: 'RS'},
  {label: 'Bosnia and Herzegovina', gl: 'BA'},
  {label: 'Montenegro', gl: 'ME'},
  {label: 'North Macedonia', gl: 'MK'},
  {label: 'Estonia', gl: 'EE'},
  {label: 'Latvia', gl: 'LV'},
  {label: 'Lithuania', gl: 'LT'},
  {label: 'Ukraine', gl: 'UA'},
  {label: 'Belarus', gl: 'BY'},
  {label: 'Moldova', gl: 'MD'},
  {label: 'Georgia', gl: 'GE'},
  {label: 'Azerbaijan', gl: 'AZ'},
  {label: 'Russia', gl: 'RU'},
  {label: 'United States', gl: 'US'},
  {label: 'Canada', gl: 'CA'},
  {label: 'Mexico', gl: 'MX'},
  {label: 'Brazil', gl: 'BR'},
  {label: 'Argentina', gl: 'AR'},
  {label: 'Chile', gl: 'CL'},
  {label: 'Colombia', gl: 'CO'},
  {label: 'Peru', gl: 'PE'},
  {label: 'Venezuela', gl: 'VE'},
  {label: 'Ecuador', gl: 'EC'},
  {label: 'Bolivia', gl: 'BO'},
  {label: 'Paraguay', gl: 'PY'},
  {label: 'Uruguay', gl: 'UY'},
  {label: 'Costa Rica', gl: 'CR'},
  {label: 'Panama', gl: 'PA'},
  {label: 'Guatemala', gl: 'GT'},
  {label: 'Honduras', gl: 'HN'},
  {label: 'El Salvador', gl: 'SV'},
  {label: 'Nicaragua', gl: 'NI'},
  {label: 'Dominican Republic', gl: 'DO'},
  {label: 'Puerto Rico', gl: 'PR'},
  {label: 'Jamaica', gl: 'JM'},
  {label: 'Egypt', gl: 'EG'},
  {label: 'Morocco', gl: 'MA'},
  {label: 'Algeria', gl: 'DZ'},
  {label: 'Tunisia', gl: 'TN'},
  {label: 'Libya', gl: 'LY'},
  {label: 'Nigeria', gl: 'NG'},
  {label: 'Ghana', gl: 'GH'},
  {label: 'Senegal', gl: 'SN'},
  {label: 'Kenya', gl: 'KE'},
  {label: 'Tanzania', gl: 'TZ'},
  {label: 'Uganda', gl: 'UG'},
  {label: 'South Africa', gl: 'ZA'},
  {label: 'Zimbabwe', gl: 'ZW'},
  {label: 'Australia', gl: 'AU'},
  {label: 'New Zealand', gl: 'NZ'},
  {label: 'Papua New Guinea', gl: 'PG'},
];

/** The languages explore's videos are in, in the core's order (a language's
 * place here is what the core is asked), "All languages" first. */
export const LANGUAGES: string[] = [
  'All languages',
  'Chinese',
  'Japanese',
  'Korean',
  'English',
  'Spanish',
  'French',
  'German',
  'Portuguese',
  'Russian',
  'Arabic',
  'Hindi',
  'Thai',
  'Vietnamese',
  'Italian',
  'Dutch',
  'Turkish',
  'Indonesian',
  'Malay',
  'Filipino',
  'Polish',
  'Ukrainian',
  'Czech',
  'Romanian',
  'Hungarian',
  'Greek',
  'Swedish',
  'Norwegian',
  'Danish',
  'Finnish',
  'Hebrew',
  'Persian',
  'Urdu',
  'Bengali',
  'Tamil',
  'Telugu',
  'Afrikaans',
  'Amharic',
  'Azerbaijani',
  'Belarusian',
  'Bulgarian',
  'Esperanto',
  'Estonian',
  'Basque',
  'Galician',
  'Gujarati',
  'Armenian',
  'Icelandic',
  'Javanese',
  'Georgian',
  'Khmer',
  'Kannada',
  'Latin',
  'Lao',
  'Lithuanian',
  'Latvian',
  'Macedonian',
  'Malayalam',
  'Mongolian',
  'Marathi',
  'Burmese',
  'Nepali',
  'Punjabi',
  'Sinhala',
  'Slovak',
  'Albanian',
  'Sundanese',
  'Swahili',
  'Tigrinya',
  'Turkmen',
  'Uzbek',
];

/** The region picked, by its `gl`; empty for any. */
export const exploreRegion = signal('');
/** The language picked, by its place in [LANGUAGES]; 0 for any. */
export const exploreLanguage = signal(0);

const KEY = 'exploreFilters';

function save(): void {
  void Storage.setItem(
    KEY,
    JSON.stringify({region: exploreRegion(), language: exploreLanguage()}),
  );
}

/** Picks the region ([gl], empty for any) and keeps it. */
export function pickRegion(gl: string): void {
  exploreRegion.set(gl);
  save();
}

/** Picks the language (its place in [LANGUAGES]) and keeps it. */
export function pickLanguage(index: number): void {
  exploreLanguage.set(index);
  save();
}

/** Reads the kept choices. */
export async function startExploreFilters(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept = (raw ? JSON.parse(raw) : {}) as {
      region?: unknown;
      language?: unknown;
    };
    if (REGIONS.some(r => r.gl === kept.region))
      exploreRegion.set(kept.region as string);
    if (
      typeof kept.language === 'number' &&
      Number.isInteger(kept.language) &&
      kept.language >= 0 &&
      kept.language < LANGUAGES.length
    )
      exploreLanguage.set(kept.language);
  } catch {
    // A damaged file leaves the filters off.
  }
}
