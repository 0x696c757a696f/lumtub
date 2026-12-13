import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../app/comments_loader.dart';
import '../app_preferences.dart' show AppPreferences;
import '../church_wording.dart';
import '../l10n/l10n.dart';
import '../models.dart';
import '../youtube_comments.dart';
import 'app_icons.dart';
import 'common.dart';
import 'emoji_picker.dart';
import 'haptics.dart';
import 'linked_text.dart';
import 'live_chat_input.dart';
import 'motion.dart';
import 'pages/channel_page.dart';
import 'rating_buttons.dart';
import 'reveal.dart';
import 'theme.dart';
import 'translatable.dart';

/// The comments under a video or a post: sort order, comments with their
/// replies, and a button for more. It loads when first shown.
class CommentsSection extends StatefulWidget {
  const CommentsSection(
      {super.key,
      required this.controller,
      this.videoId,
      this.postId,
      this.creator,
      this.onSeek,
      this.scrollable = false,
      this.sliver = false,
      this.padding = EdgeInsets.zero});
  final AppController controller;

  /// Scrolls by itself and builds only the comments on screen; otherwise it
  /// sits in the page's own scrolling column.
  final bool scrollable;

  /// A sliver in the page's own scroll view, built only as far as it is
  /// scrolled into view; it loads once it first comes near the screen.
  final bool sliver;
  final EdgeInsets padding;
  final String? videoId;
  final String? postId;

  /// The channel of the video or post, whose picture marks the comments
  /// it liked.
  final ChannelRef? creator;

  /// Seeks the video when a timestamp in a comment is clicked.
  final void Function(Duration position)? onSeek;

  @override
  State<CommentsSection> createState() => _CommentsSectionState();
}

class _CommentsSectionState extends State<CommentsSection> {
  late final _loader =
      CommentsLoader(widget.controller.comments, videoId: widget.videoId, postId: widget.postId);
  bool _asked = false;

  /// Whether comments were listed at the last build, and whether the
  /// first ones are being built now: those come in where the spinner was;
  /// ones scrolled to later are simply there.
  bool _listed = false;
  bool _arriving = false;

  @override
  void initState() {
    super.initState();
    if (!widget.sliver) _load();
  }

  void _load() {
    if (_asked || !mounted) return;
    _asked = true;
    unawaited(_loader.loadMore());
  }

  /// The comment a reply is being written to.
  String? _replyingTo;

  /// 搜索评论: open, and the words looked for.
  bool _searching = false;
  List<String> _words = const [];
  final _search = TextEditingController();

  @override
  void dispose() {
    _loader.dispose();
    _search.dispose();
    super.dispose();
  }

  void _toggleSearch() {
    setState(() {
      _searching = !_searching;
      if (!_searching) {
        _search.clear();
        _words = const [];
        _loader.stopLoadingAll();
      }
    });
  }

  /// The comments last filtered, from which list and settings.
  List<YoutubeComment> _from = const [];
  List<YoutubeComment> _shown = const [];
  Object? _shownBy;

  /// [comments] without those of blocked commenters and, while searching,
  /// those that do not match. A page loaded onto the end is filtered alone,
  /// not the whole list again for every page.
  List<YoutubeComment> _shownOf(List<YoutubeComment> comments, AppPreferences prefs) {
    bool keep(YoutubeComment c) =>
        !prefs.blocksCommenter(c.author, c.channelId) && (_words.isEmpty || _matches(c));
    // A search also looks in replies, which load apart: it filters anew.
    if (_words.isNotEmpty) {
      return [
        for (final c in comments)
          if (keep(c)) c
      ];
    }
    final from = _from;
    final grown = identical(_shownBy, prefs) &&
        from.isNotEmpty &&
        comments.length >= from.length &&
        identical(comments.first, from.first) &&
        identical(comments[from.length - 1], from.last);
    final shown = grown && comments.length == from.length
        ? _shown
        : [
            if (grown) ..._shown,
            for (var i = grown ? from.length : 0; i < comments.length; i++)
              if (keep(comments[i])) comments[i]
          ];
    _from = comments;
    _shown = shown;
    _shownBy = prefs;
    return shown;
  }

  /// [comment], or one of its loaded replies, holds the words searched.
  bool _matches(YoutubeComment comment) =>
      commentMatches(comment, _words) ||
      (_loader.replies[comment.id]?.replies.any((reply) => commentMatches(reply, _words)) ?? false);

  Widget _searchBar(BuildContext context) {
    final loader = _loader;
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        CallbackShortcuts(
          bindings: {const SingleActivator(LogicalKeyboardKey.escape): _toggleSearch},
          child: OwnScrollMemory(
              child: TextField(
            controller: _search,
            autofocus: true,
            decoration: InputDecoration(
              isDense: true,
              prefixIcon: Icon(AppIcons.magnifyingGlass, size: 20),
              hintText: tr('Search comment text or authors'),
              border: const OutlineInputBorder(),
              suffixIcon: IconButton(
                  tooltip: tr('Close search'),
                  icon: Icon(AppIcons.x, size: 18),
                  onPressed: _toggleSearch),
            ),
            onChanged: (text) => setState(() => _words = commentQueryWords(text)),
          )),
        ),
        const SizedBox(height: 4),
        // The button goes under the line when a translation leaves the line
        // too little room beside it.
        Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            runSpacing: 2,
            children: [
              Text(
                loader.loadingAll
                    ? tr('Loading all comments… {0} so far', [loader.comments.length])
                    : tr('Searching the {0} comments loaded', [loader.comments.length]),
                style: TextStyle(color: colors.outline, fontSize: 12),
              ),
              if (loader.loadingAll)
                TextButton(onPressed: loader.stopLoadingAll, child: Text(tr('Stop')))
              else if (loader.hasMore)
                TextButton(
                    onPressed: loader.loadAll, child: Text(tr('Load all comments and search'))),
            ]),
      ]),
    );
  }

  /// Video comments are written with the account (the browser sign-in, or
  /// Google's); posts, which YouTube's API has nothing for, with the
  /// browser sign-in alone.
  bool get _canWrite => widget.videoId != null && (widget.controller.account?.active ?? false);

  YoutubeComment _own(String text) => YoutubeComment(
        id: 'own:${DateTime.now().microsecondsSinceEpoch}',
        author: widget.controller.account?.accountName ?? tr('Me'),
        avatar: widget.controller.account?.accountAvatar,
        text: text,
        published: tr('Just now'),
      );

  Future<bool> _post(String text) async {
    final posted = await widget.controller.account?.postComment(
            videoId: widget.videoId!, text: text, createParams: _loader.createParams) ??
        false;
    if (posted) _loader.addOwn(_own(text.trim()));
    return posted;
  }

  /// Writes under a post, with the cookie sign-in.
  Future<bool> _create(String text) async {
    final failed = await _loader.create(text.trim());
    if (failed == null) {
      _loader.addOwn(_own(text.trim()));
    } else if (mounted) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(failed)));
    }
    return failed == null;
  }

  Future<bool> _reply(YoutubeComment parent, String text) async {
    final posted = await widget.controller.account?.postComment(
            videoId: widget.videoId!,
            parentId: parent.id,
            text: text,
            replyParams: parent.replyParams) ??
        false;
    if (posted) {
      _loader.addOwnReply(parent, _own(text.trim()));
      if (mounted) setState(() => _replyingTo = null);
    }
    return posted;
  }

  /// The rite of the video or post commented on when it is Catholic, so
  /// translated comments use the Church's wording.
  ChurchRite? get _rite {
    final c = widget.controller;
    final creator = ChurchWording.riteOfName(widget.creator?.name ?? '');
    if (widget.videoId != null) {
      return (widget.videoId == c.playing?.id ? c.playingRite : null) ?? creator;
    }
    return creator ?? (c.channel?.id == widget.creator?.id ? c.channelRite : null);
  }

  /// [comment] and, once loaded, its replies.
  List<Widget> _thread(BuildContext context, YoutubeComment comment) {
    final loader = _loader;
    final thread = loader.replies[comment.id];
    final rite = _rite;
    Widget tile(YoutubeComment c, {bool reply = false}) => _CommentTile(
          comment: c,
          loader: loader,
          controller: widget.controller,
          rite: rite,
          onSeek: widget.onSeek,
          creator: widget.creator,
          reply: reply,
          onReply: _canWrite && !reply && !c.id.startsWith('own:')
              ? () => setState(() => _replyingTo = _replyingTo == c.id ? null : c.id)
              : null,
        );
    final error = thread?.error;
    return [
      tile(comment),
      if (_replyingTo == comment.id)
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 44, bottom: 8),
          child: CommentComposer(
              hint: tr('Reply to {0}…', [comment.author]),
              autofocus: true,
              onSubmit: (text) => _reply(comment, text),
              onCancel: () => setState(() => _replyingTo = null)),
        ),
      // Replies sit together on a quiet panel under the comment they
      // answer, so a long thread still reads as one.
      // The panel comes in, then grows as more replies arrive.
      if (thread != null)
        Reveal(
            child: Padding(
          padding: const EdgeInsetsDirectional.only(start: 44, bottom: 8),
          child: DecoratedBox(
            decoration: BoxDecoration(
                color: context.colors.onSurface.withValues(alpha: 0.05),
                borderRadius: AppStyle.cardRadius),
            child: AnimatedSize(
              duration: Motion.of(Ease.move),
              curve: Ease.curve,
              alignment: Alignment.topCenter,
              child: Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(10, 2, 8, 2),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  for (final reply in thread.replies) tile(reply, reply: true),
                  thread.loading
                      ? const Padding(
                          padding: EdgeInsets.all(8),
                          child: SizedBox(
                              width: 18,
                              height: 18,
                              child: CircularProgressIndicator(strokeWidth: 2)))
                      : error != null
                          ? ErrorBanner(tr("Couldn't load replies: {0}", [error]),
                              onRetry: () => loader.loadReplies(comment))
                          : thread.next != null
                              ? TextButton(
                                  onPressed: () => loader.loadReplies(comment),
                                  child: Text(tr('More replies')))
                              : const SizedBox.shrink(),
                ]),
              ),
            ),
          ),
        )),
    ];
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: _loader,
        builder: (context, _) {
          final colors = context.colors;
          final loader = _loader;
          final error = loader.error;
          final header = <Widget>[
            LayoutBuilder(builder: (context, constraints) {
              final order = SegmentedButton<bool>(
                showSelectedIcon: false,
                style: const ButtonStyle(visualDensity: VisualDensity.compact),
                segments: [
                  ButtonSegment(value: false, label: Text(tr('Popular'))),
                  ButtonSegment(value: true, label: Text(tr('Latest')))
                ],
                selected: {loader.newest},
                onSelectionChanged: (value) {
                  Haptics.select();
                  unawaited(loader.setNewest(value.first));
                },
              );
              final title = Text(
                  loader.count.isEmpty ? tr('Comments') : tr('Comments · {0}', [loader.count]),
                  style: Theme.of(context).textTheme.titleMedium);
              final search = IconButton(
                tooltip: tr('Search comments'),
                isSelected: _searching,
                icon: Icon(AppIcons.magnifyingGlass),
                onPressed: _toggleSearch,
              );
              final immersive = ImmersiveTranslationSwitch(controller: widget.controller);
              return constraints.maxWidth >= 520
                  ? HeadingLine(children: [
                      title,
                      Wrap(
                          spacing: 4,
                          runSpacing: 4,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [immersive, search, order])
                    ])
                  : Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      title,
                      const SizedBox(height: 8),
                      Wrap(
                          spacing: 4,
                          runSpacing: 4,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [immersive, search, order])
                    ]);
            }),
            const SizedBox(height: 8),
            // Each in a slot of its own, so opening the search keeps what
            // is being written in the composer.
            if (_searching) _searchBar(context) else const SizedBox.shrink(),
            if (_canWrite)
              CommentComposer(
                  hint: tr('Add a comment…'), onSubmit: _post, thanksFor: widget.videoId)
            else if (loader.canCreate)
              CommentComposer(hint: tr('Add a comment…'), onSubmit: _create)
            else
              const SizedBox.shrink(),
          ];
          if (loader.comments.isNotEmpty && !_listed) {
            _arriving = true;
            WidgetsBinding.instance.addPostFrameCallback((_) => _arriving = false);
          }
          _listed = loader.comments.isNotEmpty;
          final prefs = widget.controller.preferences;
          final shown = _shownOf(loader.comments, prefs);
          final footer = <Widget>[
            if (loader.loading)
              const Padding(
                  padding: EdgeInsets.all(16),
                  child: Center(
                      child: SizedBox(
                          width: 24,
                          height: 24,
                          child: CircularProgressIndicator(strokeWidth: 2.5))))
            else if (error != null)
              ErrorBanner(
                  loader.comments.isEmpty
                      ? tr("Couldn't load comments: {0}", [error])
                      : tr("Couldn't load more comments: {0}", [error]),
                  onRetry: () => loader.loadMore(retry: true))
            else if (loader.started && loader.comments.isEmpty)
              Padding(
                  padding: const EdgeInsets.symmetric(vertical: 16),
                  child: Text(tr('No comments yet, or comments are turned off'),
                      style: TextStyle(color: colors.outline)))
            else if (_words.isNotEmpty && shown.isEmpty && !loader.loadingAll)
              Padding(
                  padding: const EdgeInsets.symmetric(vertical: 16),
                  child: Text(tr('No match in the comments loaded'),
                      style: TextStyle(color: colors.outline)))
            else if (loader.hasMore)
              Center(
                  child: TextButton(
                      onPressed: loader.loadMore, child: Text(tr('Load more comments')))),
          ];
          Widget item(BuildContext context, int index) {
            // Not during the build that asked for it.
            if (!_asked) scheduleMicrotask(_load);
            if (index < header.length) return header[index];
            index -= header.length;
            if (index < shown.length) {
              return Reveal(
                  enabled: _arriving,
                  child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: _thread(context, shown[index])));
            }
            return footer[index - shown.length];
          }

          final count = header.length + shown.length + footer.length;
          if (widget.sliver) {
            return SliverPadding(
                padding: widget.padding,
                sliver: SliverList.builder(itemCount: count, itemBuilder: item));
          }
          if (!widget.scrollable) {
            return Padding(
              padding: widget.padding,
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                ...header,
                for (final comment in shown)
                  Reveal(
                      enabled: _arriving,
                      child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: _thread(context, comment))),
                ...footer,
              ]),
            );
          }
          return ListView.builder(padding: widget.padding, itemCount: count, itemBuilder: item);
        },
      );
}

class _CommentTile extends StatelessWidget {
  const _CommentTile(
      {required this.comment,
      required this.loader,
      required this.controller,
      this.rite,
      this.onSeek,
      this.creator,
      this.reply = false,
      this.onReply});
  final ChannelRef? creator;
  final YoutubeComment comment;
  final CommentsLoader loader;
  final AppController controller;
  final ChurchRite? rite;
  final void Function(Duration position)? onSeek;
  final bool reply;
  final VoidCallback? onReply;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final small = TextStyle(color: colors.outline, fontSize: 12);
    final thread = loader.replies[comment.id];
    final channelId = comment.channelId;
    final known = channelId != null && ChannelRef.isValidId(channelId);
    // Some answers (the TV app's) name the author only by @handle.
    final canOpen = known || comment.author.startsWith('@');
    void openAuthor() {
      // From a page over the app (a post's comments), go back to it first.
      if (ModalRoute.of(context) case final route? when !route.isFirst) Navigator.of(context).pop();
      if (known) {
        controller
            .openChannel(ChannelRef(channelId, comment.author.replaceFirst(RegExp(r'^@'), '')));
      } else {
        unawaited(controller.openChannelByHandle(comment.author));
      }
    }

    return Padding(
      padding: const EdgeInsetsDirectional.only(top: 8, bottom: 8),
      child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        InkWell(
          customBorder: const CircleBorder(),
          onTap: canOpen ? openAuthor : null,
          child: ChannelAvatar(
              name: comment.author.replaceFirst(RegExp(r'^@'), ''),
              image: comment.avatar,
              channelId: comment.avatar == null ? channelId : null,
              radius: reply ? 12 : 16),
        ),
        const SizedBox(width: 12),
        Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SelectionArea(
            child: Wrap(spacing: 8, crossAxisAlignment: WrapCrossAlignment.center, children: [
              if (comment.pinned) Text(tr('Pinned'), style: small.copyWith(color: colors.primary)),
              MouseRegion(
                cursor: canOpen ? SystemMouseCursors.click : MouseCursor.defer,
                child: GestureDetector(
                  onTap: canOpen ? openAuthor : null,
                  excludeFromSemantics: true,
                  child: Semantics(
                      link: canOpen,
                      onTap: canOpen ? openAuthor : null,
                      child: Text(comment.author,
                          style: TextStyle(
                              fontWeight: FontWeight.w600,
                              fontSize: 12,
                              color: comment.byUploader ? colors.primary : null))),
                ),
              ),
              Text(comment.published, style: small),
            ]),
          ),
          const SizedBox(height: 4),
          Translatable(
            controller: controller,
            rite: rite,
            text: comment.text,
            builder: (context, text) => SelectionArea(
                child: LinkedText(text,
                    style: const TextStyle(height: 1.45),
                    emojis: comment.emojis,
                    onTime: onSeek ?? (_) {},
                    onLink: openExternal)),
          ),
          const SizedBox(height: 4),
          Row(children: [
            RatingButtons(
              likes: comment.likes,
              state: loader.ratingOf(comment),
              loaded: loader.loadedRatingOf(comment),
              onRate: loader.canRate(comment) ? (want) => loader.rate(comment, want) : null,
            ),
            if (comment.hearted) ...[
              const SizedBox(width: 12),
              // As YouTube shows it: the creator's picture with a heart.
              Builder(builder: (context) {
                final name = creator?.name;
                final label = name != null && name.isNotEmpty
                    ? tr('Hearted by {0}', [name])
                    : (comment.heartTooltip ?? tr('Liked by creator'));
                final image = comment.heartAvatar ?? creator?.avatar;
                return Tooltip(
                  message: label,
                  child: Semantics(
                    label: label,
                    child: SizedBox(
                      width: 26,
                      height: 24,
                      child: Stack(clipBehavior: Clip.none, children: [
                        ExcludeSemantics(
                            child: ChannelAvatar(
                                name: name ?? '',
                                image: image,
                                channelId: creator?.id,
                                radius: 11)),
                        PositionedDirectional(
                          end: 0,
                          bottom: -1,
                          child: Icon(AppIcons.heartFill,
                              size: 12,
                              color: colors.error,
                              shadows: [Shadow(color: colors.surface, blurRadius: 2)]),
                        ),
                      ]),
                    ),
                  ),
                );
              }),
            ],
            if (onReply != null) ...[
              const SizedBox(width: 8),
              TextButton(
                style: TextButton.styleFrom(
                    visualDensity: VisualDensity.compact,
                    padding: const EdgeInsets.symmetric(horizontal: 8)),
                onPressed: onReply,
                child: Text(tr('Reply'), style: const TextStyle(fontSize: 12)),
              ),
            ],
          ]),
          if (!reply && comment.repliesToken != null)
            if (thread == null)
              // Closed, the replies show as a small panel with their count,
              // where they open.
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: Material(
                  color: colors.onSurface.withValues(alpha: 0.05),
                  borderRadius: AppStyle.cardRadius,
                  child: InkWell(
                    borderRadius: AppStyle.cardRadius,
                    onTap: () => loader.loadReplies(comment),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
                      child: Row(mainAxisSize: MainAxisSize.min, children: [
                        Text(
                            comment.replyCount > 0
                                ? tr('{0} replies', [comment.replyCount])
                                : tr('View replies'),
                            style: TextStyle(
                                fontSize: 12, fontWeight: FontWeight.w600, color: colors.primary)),
                        const SizedBox(width: 2),
                        Icon(
                            Directionality.of(context) == TextDirection.rtl
                                ? AppIcons.caretLeft
                                : AppIcons.caretRight,
                            size: 14,
                            color: colors.primary),
                      ]),
                    ),
                  ),
                ),
              )
            else
              TextButton.icon(
                style: TextButton.styleFrom(
                    padding: EdgeInsets.zero, visualDensity: VisualDensity.compact),
                onPressed: () => loader.collapse(comment),
                icon: Icon(AppIcons.caretUp, size: 18),
                label: Text(tr('Hide replies')),
              ),
        ])),
      ]),
    );
  }
}

/// A field for writing a comment or reply, with 发布 and, for replies, 取消.
class CommentComposer extends StatefulWidget {
  const CommentComposer(
      {super.key,
      required this.hint,
      required this.onSubmit,
      this.onCancel,
      this.autofocus = false,
      this.thanksFor});
  final String hint;

  /// Posts the text; returns whether it went through.
  final Future<bool> Function(String text) onSubmit;
  final VoidCallback? onCancel;
  final bool autofocus;
  final String? thanksFor;

  @override
  State<CommentComposer> createState() => _CommentComposerState();
}

class _CommentComposerState extends State<CommentComposer> {
  final _text = TextEditingController();
  final _focus = FocusNode();
  bool _sending = false;

  /// The text that last failed to post: while the field still holds it,
  /// 发布 reads 重试 and a note says it did not go through.
  String? _failedText;

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  Future<void> _send() async {
    final text = _text.text.trim();
    if (text.isEmpty || _sending) return;
    setState(() => _sending = true);
    final posted = await widget.onSubmit(text);
    if (!mounted) return;
    setState(() {
      _sending = false;
      _failedText = posted ? null : text;
    });
    if (posted) _text.clear();
  }

  @override
  Widget build(BuildContext context) {
    final small = Theme.of(context).textTheme.bodyMedium?.copyWith(fontSize: 12);
    // The field takes the whole width, as on YouTube, with its buttons
    // under it, so a narrow comments panel still leaves room to write.
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        OwnScrollMemory(
            child: TextField(
          controller: _text,
          focusNode: _focus,
          autofocus: widget.autofocus,
          enabled: !_sending,
          minLines: 1,
          maxLines: 6,
          maxLength: 10000,
          style: small,
          decoration: InputDecoration(
            hintText: widget.hint,
            hintMaxLines: 1,
            hintStyle: small?.copyWith(overflow: TextOverflow.ellipsis),
            isDense: true,
            counterText: '',
            contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            border: const OutlineInputBorder(),
          ),
        )),
        ListenableBuilder(
          listenable: _text,
          builder: (context, _) => _failedText == _text.text.trim() && !_sending
              ? Padding(
                  padding: const EdgeInsetsDirectional.only(start: Space.m, top: Space.xs),
                  child: Semantics(
                    liveRegion: true,
                    child: Text(tr("Couldn't post"),
                        style: small?.copyWith(color: Theme.of(context).colorScheme.error)),
                  ),
                )
              : const SizedBox.shrink(),
        ),
        const SizedBox(height: 4),
        Row(children: [
          if (!_sending) EmojiButton(field: _text, focus: _focus, size: 16),
          if (widget.thanksFor case final videoId?)
            IconButton(
              tooltip: tr('Super Thanks: pay and comment on YouTube in your browser'),
              icon: Icon(AppIcons.handHeart, size: 16),
              onPressed: () => unawaited(openExternal('https://www.youtube.com/watch?v=$videoId')),
            ),
          // Labels long in some languages go one under the other when the
          // panel is narrow, and wrap inside the button if still too wide.
          Expanded(
            child: Align(
              alignment: AlignmentDirectional.centerEnd,
              child: OverflowBar(
                spacing: 4,
                overflowSpacing: 4,
                overflowAlignment: OverflowBarAlignment.end,
                children: [
                  if (widget.onCancel != null)
                    TextButton(
                        style: _compact,
                        onPressed: _sending ? null : widget.onCancel,
                        child: Text(tr('Cancel'), textAlign: TextAlign.center)),
                  ListenableBuilder(
                    listenable: _text,
                    builder: (context, _) => FilledButton(
                      style: _compact,
                      onPressed: _sending || _text.text.trim().isEmpty ? null : _send,
                      child: _sending
                          ? const SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(strokeWidth: 2))
                          : Text(_failedText == _text.text.trim() ? tr('Retry') : tr('Publish'),
                              textAlign: TextAlign.center),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ]),
      ]),
    );
  }

  static const _compact = ButtonStyle(
    visualDensity: VisualDensity.compact,
    textStyle: WidgetStatePropertyAll(TextStyle(fontSize: 12)),
    padding: WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: 12)),
  );
}
