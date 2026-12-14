import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../device.dart';
import '../l10n/l10n.dart';
import '../thumbnail_cache.dart';
import '../youtube_notifications.dart';
import 'app_icons.dart';
import 'common.dart';
import 'pages/channel_page.dart' show ChannelAvatar;
import 'side_sheet.dart';
import 'theme.dart';
import 'tv/tv_layout.dart';

/// The unread count drawn on the bell: up to 99, then "99+".
String bellCount(int unseen) => unseen > 99 ? '99+' : '$unseen';

/// What a screen reader says for the bell with [unseen] new notifications.
String bellName(int unseen) =>
    unseen == 0 ? tr('Notifications') : tr('Notifications, {0} new', [bellCount(unseen)]);

/// [icon] with the bell's unread count over it, kept current by [bell].
/// The count's pill is ringed in the icon's own colour: on a skin's
/// coloured top bar or TV menu the theme's fill alone can match the
/// bar, while the icon's colour is the one made to stand out there.
class BellBadge extends StatelessWidget {
  const BellBadge({super.key, required this.bell, required this.icon});
  final NotificationBell bell;
  final Widget icon;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: bell,
        child: icon,
        builder: (context, icon) {
          final unseen = bell.unseen;
          if (unseen == 0) return icon!;
          final theme = Theme.of(context);
          final ring = IconTheme.of(context).color ?? theme.colorScheme.onSurface;
          return Stack(clipBehavior: Clip.none, children: [
            icon!,
            PositionedDirectional(
              top: -Space.xs,
              end: -Space.s,
              child: Container(
                constraints: const BoxConstraints(minWidth: 18, minHeight: 18),
                padding: const EdgeInsets.symmetric(horizontal: Space.xs),
                alignment: Alignment.center,
                decoration: ShapeDecoration(
                  color: theme.badgeTheme.backgroundColor,
                  shape: StadiumBorder(side: BorderSide(color: ring, width: 1.5)),
                ),
                child: Text(
                  bellCount(unseen),
                  style: theme.textTheme.labelSmall?.copyWith(
                      color: theme.badgeTheme.textColor, fontWeight: FontWeight.w700, height: 1.2),
                ),
              ),
            ),
          ]);
        },
      );
}

/// The top bar's bell: shown while the browser sign-in is there; opens
/// the list of notifications.
class BellButton extends StatelessWidget {
  const BellButton({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final bell = controller.bell;
    if (bell == null || !bell.available) return const SizedBox.shrink();
    return ListenableBuilder(
      listenable: bell,
      builder: (context, _) => IconButton(
        tooltip: bellName(bell.unseen),
        onPressed: () => unawaited(showNotifications(context, controller)),
        icon: BellBadge(bell: bell, icon: Icon(AppIcons.bell)),
      ),
    );
  }
}

/// Opens the account's notifications: a side sheet in a wide window and
/// on a TV, a sheet from the bottom on a phone, else a dialog.
Future<void> showNotifications(BuildContext context, AppController controller) async {
  final bell = controller.bell;
  if (bell == null) return;
  final opened =
      await showPanel<YoutubeNotice>(context, (context) => NotificationsPanel(bell: bell));
  if (opened == null || !context.mounted) return;
  if (!await controller.openNotice(opened)) {
    final link = opened.link;
    if (link != null) await openExternal(link);
  }
}

/// The list of notifications inside [showNotifications]; picking one
/// closes it with that notification.
class NotificationsPanel extends StatefulWidget {
  const NotificationsPanel({super.key, required this.bell});
  final NotificationBell bell;

  @override
  State<NotificationsPanel> createState() => _NotificationsPanelState();
}

class _NotificationsPanelState extends State<NotificationsPanel> {
  @override
  void initState() {
    super.initState();
    // After this frame: reading notifies the bell's other listeners (the
    // badge), which must not happen while the tree builds.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(widget.bell.open());
    });
  }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final list = ListenableBuilder(
      listenable: widget.bell,
      builder: (context, _) => _body(context),
    );
    return PanelDialog(
      title: Semantics(header: true, child: Text(tr('Notifications'))),
      // In a dialog the list needs a size; a sheet gives it one.
      content: inSheet(context)
          ? list
          : SizedBox(width: 440, height: math.min(520, size.height * 0.6), child: list),
    );
  }

  Widget _body(BuildContext context) {
    final bell = widget.bell;
    if (!bell.loaded) {
      final error = bell.error;
      if (error == null) {
        return Center(
          child: Semantics(
            liveRegion: true,
            label: tr('Loading…'),
            child: const CircularProgressIndicator(),
          ),
        );
      }
      return _Message(
        text: error,
        action: TextButton(onPressed: () => unawaited(bell.open()), child: Text(tr('Retry'))),
      );
    }
    final notices = bell.notices;
    if (notices.isEmpty) {
      return _Message(
          text: tr('No notifications yet. New videos and replies from YouTube show up here.'));
    }
    final footer = bell.hasMore || bell.error != null;
    return ListView.builder(
      padding: const EdgeInsets.symmetric(vertical: Space.s),
      itemCount: notices.length + (footer ? 1 : 0),
      itemBuilder: (context, i) {
        if (i < notices.length) {
          // Near the end of what is read: the next page follows on its own.
          if (i >= notices.length - 3 && bell.hasMore && !bell.loading) {
            WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(bell.loadMore()));
          }
          return NoticeRow(
            notice: notices[i],
            onTap: () => Navigator.of(context).pop(notices[i]),
          );
        }
        if (bell.loading) {
          return const Padding(
            padding: EdgeInsets.all(Space.l),
            child: Center(child: CircularProgressIndicator()),
          );
        }
        // A button too, so a remote or keyboard reaches the next page and
        // a failed page can be tried again.
        return Padding(
          padding: const EdgeInsets.all(Space.s),
          child: Center(
            child: TextButton(
              onPressed: () => unawaited(bell.loadMore()),
              child: Text(bell.error == null ? tr('More') : tr('Retry')),
            ),
          ),
        );
      },
    );
  }
}

class _Message extends StatelessWidget {
  const _Message({required this.text, this.action});
  final String text;
  final Widget? action;

  @override
  Widget build(BuildContext context) => Center(
        child: Padding(
          padding: const EdgeInsets.all(Space.xl),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Semantics(
              liveRegion: true,
              child: Text(text,
                  textAlign: TextAlign.center,
                  style: context.text.bodyMedium?.copyWith(color: context.colors.onSurfaceVariant)),
            ),
            if (action != null) ...[const SizedBox(height: Space.m), action!],
          ]),
        ),
      );
}

/// One notification: who sent it, what it says, when, and the video's
/// picture. Unread ones are in bold with a dot, and say so when read
/// aloud.
class NoticeRow extends StatelessWidget {
  const NoticeRow({super.key, required this.notice, required this.onTap});
  final YoutubeNotice notice;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final text = context.text;
    final picture = notice.picture;
    final spoken = [
      if (!notice.read) tr('Unread'),
      notice.message,
      if (notice.sent.isNotEmpty) notice.sent,
    ].join(', ');
    // One stop for a screen reader, as a card is (ACCESSIBILITY.md rule 3).
    return Semantics(
      label: spoken,
      button: true,
      onTap: onTap,
      excludeSemantics: true,
      child: InkWell(
        onTap: onTap,
        borderRadius: AppStyle.cardRadius,
        child: ConstrainedBox(
          constraints: BoxConstraints(minHeight: Device.tv ? TvLayout.focusMin : 48),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: Space.s, vertical: Space.s),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              SizedBox(
                width: Space.s,
                height: 40,
                child: notice.read
                    ? null
                    : Center(
                        child: Container(
                          width: 6,
                          height: 6,
                          decoration: BoxDecoration(color: colors.primary, shape: BoxShape.circle),
                        ),
                      ),
              ),
              const SizedBox(width: Space.xs),
              ChannelAvatar(name: notice.message, radius: 20, image: notice.avatar),
              const SizedBox(width: Space.m),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(
                    notice.message,
                    maxLines: 3,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodyMedium
                        ?.copyWith(fontWeight: notice.read ? FontWeight.w400 : FontWeight.w600),
                  ),
                  if (notice.sent.isNotEmpty) ...[
                    const SizedBox(height: Space.xxs),
                    Text(notice.sent,
                        style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                  ],
                ]),
              ),
              if (picture != null) ...[
                const SizedBox(width: Space.m),
                ClipRRect(
                  borderRadius: BorderRadius.circular(Radii.s),
                  child: Image(
                    image: ResizeImage.resizeIfNeeded(192, null, CachedThumbnail(picture, null)),
                    width: 96,
                    height: 54,
                    fit: BoxFit.cover,
                    color: context.pictureWarmth,
                    colorBlendMode: BlendMode.multiply,
                    errorBuilder: (context, error, stack) => SizedBox(
                        width: 96,
                        height: 54,
                        child: ColoredBox(color: colors.surfaceContainerHighest)),
                  ),
                ),
              ],
            ]),
          ),
        ),
      ),
    );
  }
}
