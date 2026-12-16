import { Image, type JSX, List, resource, signal, Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { YouTube, type CommentPage, type CommentRow } from "lumtub-native";
import { language, tr, trMessage } from "../app/l10n";
import { Button, Spinner, space, type } from "../ui";
import { ImmersiveSwitch, Translatable } from "./translatable";

/** The avatar's size beside a comment, in points. */
const AVATAR = 36;
/** A reply's avatar. */
const REPLY_AVATAR = 24;

/** The comments under video [id], or under community post [id] with
 * [post] (lib/ui/comments_view.dart): popular or latest first, a page at a
 * time, each comment's replies under it on request. [header] goes above
 * them in the same scrolling list. */
export function Comments(props: { id: string; post?: boolean; header?: JSX.Element }) {
  const newest = signal(false);
  const more = signal<CommentRow[]>([]);
  const continuation = signal<string | null>(null);
  const loadingMore = signal(false);
  const moreFailed = signal<unknown>(undefined);

  const first = resource(
    () => `${props.id} ${newest()} ${language()}`,
    async (): Promise<CommentPage> => {
      more.set([]);
      moreFailed.set(undefined);
      const page = await (props.post ? YouTube.postComments : YouTube.comments)(props.id, newest(), language());
      continuation.set(page.continuation ?? null);
      return page;
    },
  );
  const comments = () => [...(first()?.comments ?? []), ...more()];

  async function loadMore() {
    const token = continuation();
    const asked = first();
    if (!token || loadingMore() || first.loading()) return;
    loadingMore.set(true);
    moreFailed.set(undefined);
    try {
      const page = await YouTube.moreComments(token, props.post === true, language());
      if (first() !== asked) return;
      const seen = new Set(comments().map((c) => c.id));
      more.set([...more(), ...page.comments.filter((c) => !seen.has(c.id))]);
      continuation.set(page.continuation ?? null);
    } catch (error) {
      moreFailed.set(error);
    } finally {
      loadingMore.set(false);
    }
  }

  const heading = () => (first()?.count ? tr("Comments · {0}", first()!.count) : tr("Comments"));
  const header = (
    <View>
      {props.header}
      <View style={{ flexDirection: "row", alignItems: "center", gap: space.sm, paddingHorizontal: space.lg, paddingTop: space.sm, paddingBottom: space.xs }}>
        <Text class="text-foreground" role="header" style={{ fontSize: type.title, fontWeight: "600", flex: 1 }}>
          {heading()}
        </Text>
        <ImmersiveSwitch />
        <Button label={tr("Popular")} variant="ghost" size="sm" active={!newest()} onPress={() => newest.set(false)} />
        <Button label={tr("Latest")} variant="ghost" size="sm" active={newest()} onPress={() => newest.set(true)} />
      </View>
    </View>
  );
  const footer = () => (
    <View style={{ padding: space.lg, alignItems: "center", gap: space.sm }}>
      <If when={first.loading() || loadingMore()}>
        <Spinner label={tr("Loading…")} />
      </If>
      <If when={!first.loading() && first.error()}>
        <Text class="text-muted-foreground" style={{ fontSize: type.body, textAlign: "center" }}>{trMessage(first.error())}</Text>
        <Button label={tr("Retry")} icon="arrowClockwise" variant="secondary" size="sm" onPress={() => first.refetch()} />
      </If>
      <If when={!first.loading() && !first.error() && comments().length === 0}>
        <Text class="text-muted-foreground" style={{ fontSize: type.body, textAlign: "center" }}>
          {tr("No comments yet, or comments are turned off")}
        </Text>
      </If>
      <If when={!loadingMore() && moreFailed() !== undefined}>
        <Button label={tr("Load more comments")} icon="arrowClockwise" variant="secondary" size="sm" onPress={loadMore} />
      </If>
    </View>
  );

  return (
    <List each={comments()} keyExtractor={(c) => c.id} onLoadMore={loadMore} header={header} footer={footer()} style={{ flex: 1 }} contentClass="pb-4">
      {(comment) => <CommentView comment={comment()} post={props.post === true} />}
    </List>
  );
}

/** One comment: avatar, author, when, the text, likes, and its replies. */
function CommentView(props: { comment: CommentRow; post: boolean; reply?: boolean }) {
  const open = signal(false);
  const replies = signal<CommentRow[]>([]);
  const next = signal<string | null>(null);
  const loading = signal(false);
  const failed = signal<unknown>(undefined);
  const size = () => (props.reply ? REPLY_AVATAR : AVATAR);

  async function load(token: string) {
    loading.set(true);
    failed.set(undefined);
    try {
      const page = await YouTube.moreComments(token, props.post, language());
      replies.set([...replies(), ...page.comments]);
      next.set(page.continuation ?? null);
    } catch (error) {
      failed.set(error);
    } finally {
      loading.set(false);
    }
  }
  function toggle() {
    const token = props.comment.repliesToken;
    if (open()) return open.set(false);
    open.set(true);
    if (replies().length === 0 && token) void load(token);
  }

  const marks = () =>
    [props.comment.pinned ? tr("Pinned") : "", props.comment.hearted ? tr("Liked by creator") : ""].filter((m) => m).join(" · ");
  return (
    <View style={{ flexDirection: "row", gap: space.md, paddingHorizontal: props.reply ? 0 : space.lg, paddingVertical: space.sm }}>
      <If when={props.comment.avatar} else={<View class="bg-muted rounded-full" style={{ width: size(), height: size() }} />}>
        <Image src={props.comment.avatar} accessible={false} class="bg-muted rounded-full" style={{ width: size(), height: size() }} />
      </If>
      <View style={{ flex: 1, gap: 2 }}>
        <If when={marks()}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{marks()}</Text>
        </If>
        <View style={{ flexDirection: "row", gap: space.sm, alignItems: "baseline" }}>
          <Text
            class={props.comment.byUploader ? "text-primary" : "text-foreground"}
            style={{ fontSize: type.body, fontWeight: "600", flexShrink: 1, numberOfLines: 1 }}
          >
            {props.comment.author}
          </Text>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{props.comment.published}</Text>
        </View>
        <Translatable
          text={props.comment.text}
          render={(text, look) => (
            <Text class={`${look || "text-foreground"} select-text`} style={{ fontSize: type.body }}>
              {text}
            </Text>
          )}
        />
        <If when={props.comment.likes}>
          <Text class="text-muted-foreground" style={{ fontSize: type.caption }}>{`${tr("Like")} ${props.comment.likes}`}</Text>
        </If>
        <If when={!props.reply && props.comment.repliesToken}>
          <View style={{ flexDirection: "row" }}>
            <BaseButton
              accessibilityLabel={open() ? tr("Hide replies") : tr("{0} replies", props.comment.replies)}
              onPress={toggle}
              class="rounded-(--radius) hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
              style={{ paddingHorizontal: space.sm, paddingVertical: space.xs }}
            >
              <Text class="text-primary" style={{ fontSize: type.body, fontWeight: "600" }}>
                {open() ? tr("Hide replies") : tr("{0} replies", props.comment.replies)}
              </Text>
            </BaseButton>
          </View>
        </If>
        <If when={open()}>
          <View style={{ gap: space.xs }}>
            <Each of={replies()} key={(r: CommentRow) => r.id}>
              {(reply) => <CommentView comment={reply()} post={props.post} reply />}
            </Each>
            <If when={loading()}>
              <Spinner label={tr("Loading…")} />
            </If>
            <If when={!loading() && (next() || failed() !== undefined)}>
              <View style={{ flexDirection: "row" }}>
                <Button
                  label={failed() !== undefined ? tr("Retry") : tr("More replies")}
                  variant="ghost"
                  size="sm"
                  onPress={() => {
                    const token = next() ?? props.comment.repliesToken;
                    if (token) void load(token);
                  }}
                />
              </View>
            </If>
          </View>
        </If>
      </View>
    </View>
  );
}
