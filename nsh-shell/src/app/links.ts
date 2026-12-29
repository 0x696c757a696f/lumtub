// A YouTube link typed or pasted into search opens what it names instead
// of searching for its text (lib/app/search_actions.dart `search`).

import {YouTube} from 'lumtub-native';
import {remember} from './history';
import {language, trMessage} from './l10n';
import {navigate} from './nav';
import {say} from './say';

/** Opens what [query] links to and resolves true, or resolves false when
 * it is words to search for. */
export async function openLink(query: string): Promise<boolean> {
  try {
    const target = await YouTube.link(query, language());
    if (!target) return false;
    const {item, channel} = target;
    if (item?.kind === 'playlist') {
      navigate({name: 'youtubePlaylist', playlist: item});
    } else if (item) {
      remember(item);
      navigate({name: 'watch', video: item});
    } else if (channel) {
      navigate({
        name: 'channel',
        channel,
        ...(target.post ? {tab: 'posts', post: target.post} : {}),
      });
    }
  } catch (error) {
    say(trMessage(error));
  }
  return true;
}
