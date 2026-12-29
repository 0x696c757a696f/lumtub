// What was pressed here under comments and posts, shown ahead of the next
// load (lib/app/comments_loader.dart `rate`, lib/app/posts_loader.dart).

import {
  Account,
  type CommentRating,
  CommentRatings,
  type PollChoice,
} from 'lumtub-native';
import {signal, untracked} from 'nsh';
import {trMessage} from './l10n';
import {say} from './say';

/** The most presses kept; the oldest goes first. */
const KEPT = 500;

/** Values by comment or post id: [press] shows one at once and takes it back
 * when YouTube refuses [action]. */
function ahead<T>() {
  const kept = signal<ReadonlyMap<string, T>>(new Map());
  function put(id: string, value?: T): void {
    const next = new Map(untracked(kept));
    next.delete(id);
    if (value !== undefined) next.set(id, value);
    if (next.size > KEPT) next.delete([...next.keys()][0]!);
    kept.set(next);
  }
  return {
    of: (id: string) => kept().get(id),
    async press(id: string, value: T, action: string): Promise<void> {
      const before = untracked(kept).get(id);
      put(id, value);
      try {
        await Account.rateComment(action);
      } catch (error) {
        put(id, before);
        say(trMessage(error));
      }
    },
  };
}

/** A comment's or a post's likes, and its buttons when its page had them. */
export interface Rated {
  likes: string;
  rating?: CommentRating;
}

const rated = ahead<Rated>();
const voted = ahead<PollChoice[]>();

/** [loaded] as last pressed here. */
export const ratedNow = (id: string, loaded: Rated): Rated =>
  rated.of(id) ?? loaded;

/** Presses like or dislike ([want]) on comment or post [id]. */
export function rate(id: string, {likes, rating}: Rated, want: string): void {
  const next = rating && CommentRatings.press(rating, likes, want);
  if (next) void rated.press(id, next, next.action);
}

/** Post [id]'s poll [choices] as last voted here. */
export const votedNow = (id: string, choices: PollChoice[]): PollChoice[] =>
  voted.of(id) ?? choices;

/** Votes for choice [index] of post [id]'s poll, or takes the vote back. */
export function vote(id: string, choices: PollChoice[], index: number): void {
  const next = CommentRatings.vote(choices, index);
  if (next) void voted.press(id, next.choices, next.action);
}
