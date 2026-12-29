// Signing in on a service's own page (lib/google_auth.dart `openInBrowser`),
// which comes back to this device by itself.
import {openUrl} from 'nsh';
import {Phone} from 'lumtub-native';

import {tr} from './l10n';
import {say} from './say';

/** What the browser says once it came back: the title and line of success,
 * then of failure. */
export const comeBackPages = () => [
  tr('Signed in successfully'),
  tr('You can close this page and return to Lumtub.'),
  tr("Sign-in wasn't completed"),
  tr('Go back to Lumtub and try again.'),
];

/** Opens a sign-in's [page]: over the app where the browser would stop it
 * (iOS), else in the browser. The sign-in is [givenUp] when the page does
 * not open or the user closes it. */
export async function openSignIn(
  page: string,
  givenUp: () => void,
): Promise<void> {
  try {
    if (await Phone.signInSheet(page)) givenUp();
    else await openUrl(page);
  } catch {
    givenUp();
    say(tr("Couldn't open the browser"));
  }
}
