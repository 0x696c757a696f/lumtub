import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart';

import '../device.dart';
import '../l10n/l10n.dart';
import '../system_env.dart';
import '../widgets/position_ticks.dart';
import 'app_icons.dart';
import 'dialog_growth.dart';
import 'motion.dart';
import 'reveal.dart';
import 'side_sheet.dart';
import 'theme.dart';
import 'tv/tv_layout.dart';

export '../models.dart' show formatBytes;

/// A player's [coarsePosition], made once and kept while the player stays
/// the same, so a [StreamBuilder] keeps its subscription when it is built
/// again. Each builder needs one of its own: the thinning keeps state.
class KeptPositions {
  KeptPositions({this.step = const Duration(milliseconds: 250)});
  final Duration step;
  Player? _player;
  Stream<Duration>? _stream;

  Stream<Duration> of(Player player) {
    if (!identical(player, _player) || _stream == null) {
      _player = player;
      _stream = coarsePosition(player, step: step);
    }
    return _stream!;
  }
}

/// Whether a scrolled list is close enough to its end to fetch the next
/// page: two screens ahead, so it usually arrives before the user gets there.
bool nearListEnd(ScrollMetrics metrics) =>
    metrics.extentAfter < (metrics.viewportDimension * 2).clamp(1200, double.infinity);

/// Calls [onNearEnd] when the vertical list in [child] is [nearListEnd],
/// while scrolling and also when its content changes size, so a first page
/// too short to scroll on a tall window still brings the next one.
class NearEndListener extends StatelessWidget {
  const NearEndListener(
      {super.key, required this.onNearEnd, required this.child, this.enabled = true});
  final VoidCallback onNearEnd;
  final bool enabled;
  final Widget child;

  bool _check(ScrollMetrics metrics, int depth) {
    if (enabled &&
        depth == 0 &&
        metrics.axis == Axis.vertical &&
        metrics.hasContentDimensions &&
        nearListEnd(metrics)) {
      onNearEnd();
    }
    return false;
  }

  @override
  Widget build(BuildContext context) => NotificationListener<ScrollMetricsNotification>(
        onNotification: (n) => _check(n.metrics, n.depth),
        child: NotificationListener<ScrollNotification>(
            onNotification: (n) => _check(n.metrics, n.depth), child: child),
      );
}

/// Keeps a text field's own scrolling out of the page's memory. A field
/// scrolls its text, and with no key of its own it would share where it
/// was kept with the list it sits in: it reads the list's place back, finds
/// it far past its end, settles at the start and keeps that, so the list
/// came back at the top the next time.
class OwnScrollMemory extends StatefulWidget {
  const OwnScrollMemory({super.key, required this.child});
  final Widget child;

  @override
  State<OwnScrollMemory> createState() => _OwnScrollMemoryState();
}

class _OwnScrollMemoryState extends State<OwnScrollMemory> {
  final _bucket = PageStorageBucket();

  @override
  Widget build(BuildContext context) => PageStorage(bucket: _bucket, child: widget.child);
}

/// Around a one-line text field in a page, such as a search: the arrow
/// keys up and down (a TV remote's too) leave it for what is above or
/// below once the caret is at that end of the text, and Esc leaves it for
/// the page, as they would leave a button. Without it the field keeps the
/// arrows and the focus is caught in it. While an input method is still
/// composing, the keys are its own.
class LeavesByKeys extends StatelessWidget {
  const LeavesByKeys({super.key, required this.child});
  final Widget child;

  static KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final key = event.logicalKey;
    final up = key == LogicalKeyboardKey.arrowUp;
    final down = key == LogicalKeyboardKey.arrowDown;
    final escape = key == LogicalKeyboardKey.escape;
    if (!up && !down && !escape) return KeyEventResult.ignored;
    final focus = FocusManager.instance.primaryFocus;
    final context = focus?.context;
    if (focus == null || context == null) return KeyEventResult.ignored;
    final editable = context.widget is EditableText
        ? (context as StatefulElement).state as EditableTextState
        : context.findAncestorStateOfType<EditableTextState>();
    if (editable == null || editable.widget.maxLines != 1) return KeyEventResult.ignored;
    final value = editable.textEditingValue;
    if (value.composing.isValid && !value.composing.isCollapsed) return KeyEventResult.ignored;
    if (escape) {
      if (event is! KeyDownEvent) return KeyEventResult.ignored;
      focus.unfocus(disposition: UnfocusDisposition.previouslyFocusedChild);
      return KeyEventResult.handled;
    }
    final selection = value.selection;
    final atEnd = !selection.isValid ||
        (selection.isCollapsed && selection.baseOffset == (up ? 0 : value.text.length));
    if (!atEnd) return KeyEventResult.ignored;
    return focus.focusInDirection(up ? TraversalDirection.up : TraversalDirection.down)
        ? KeyEventResult.handled
        : KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onKeyEvent: _onKey,
      child: OwnScrollMemory(child: child));
}

/// What a page shows again when it comes back after the watch page or
/// another page was over it, such as a picked channel or tab: kept by
/// [name] in the storage the pages share, which lasts while the app runs.
class PageMemory<T extends Object> {
  PageMemory(this.name);
  final String name;
  PageStorageBucket? _bucket;
  BuildContext? _context;

  /// What was kept, if anything; also finds where to keep it.
  T? recall(BuildContext context) {
    _bucket = PageStorage.maybeOf(context);
    _context = context;
    final value = _bucket?.readState(context, identifier: name);
    return value is T ? value : null;
  }

  void keep(T value) {
    final bucket = _bucket;
    final context = _context;
    if (bucket != null && context != null) bucket.writeState(context, value, identifier: name);
  }
}

/// Full-area message for empty, error and not-yet-available states.
class StatusView extends StatelessWidget {
  const StatusView(
      {super.key,
      required this.icon,
      required this.title,
      this.message,
      this.action,
      this.error = false});
  final IconData icon;
  final String title;
  final String? message;
  final Widget? action;
  final bool error;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Center(
        child: SingleChildScrollView(
      padding: const EdgeInsets.all(32),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 460),
        // Comes in once, so the state reads as arrived rather than blinked in.
        child: Entrance(
            child: Column(mainAxisSize: MainAxisSize.min, children: [
          Container(
            width: 72,
            height: 72,
            decoration: BoxDecoration(
                color: error ? colors.errorContainer : colors.secondaryContainer,
                shape: BoxShape.circle),
            child: Icon(icon,
                size: 34, color: error ? colors.onErrorContainer : colors.onSecondaryContainer),
          ),
          const SizedBox(height: 16),
          Semantics(
              header: true,
              liveRegion: true,
              child: Text(title,
                  textAlign: TextAlign.center,
                  style: context.text.titleLarge?.copyWith(fontWeight: FontWeight.w600))),
          if (message != null) ...[
            const SizedBox(height: 8),
            Text(message!,
                textAlign: TextAlign.center,
                maxLines: 6,
                overflow: TextOverflow.ellipsis,
                style:
                    context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant, height: 1.5)),
          ],
          if (action != null) ...[const SizedBox(height: 16), action!],
        ])),
      ),
    ));
  }
}

/// Inline error with an optional retry, for errors below existing content.
class ErrorBanner extends StatelessWidget {
  const ErrorBanner(this.message, {super.key, this.onRetry, this.retryLabel});
  final String message;
  final VoidCallback? onRetry;

  /// What the button says, when it does something other than retry.
  final String? retryLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    // Said by the screen reader as it appears, wherever focus is.
    return Reveal(
        child: Semantics(
            container: true,
            liveRegion: true,
            child: Container(
              padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 8, 8),
              decoration:
                  BoxDecoration(color: colors.errorContainer, borderRadius: AppStyle.cardRadius),
              child: Row(children: [
                Icon(AppIcons.warningCircle, color: colors.onErrorContainer, size: 20),
                const SizedBox(width: 12),
                Expanded(
                    child: SelectableText(message,
                        minLines: 1,
                        maxLines: 8,
                        style: TextStyle(color: colors.onErrorContainer))),
                if (onRetry != null)
                  TextButton(onPressed: onRetry, child: Text(retryLabel ?? tr('Retry'))),
              ]),
            )));
  }
}

/// Settings group: a section title above a card.
class PreferenceCard extends StatelessWidget {
  const PreferenceCard({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => Card(child: child);
}

/// Heading used at the top of each page.
class PageHeader extends StatelessWidget {
  const PageHeader(this.title, {super.key, this.subtitle, this.trailing});
  final String title;
  final String? subtitle;
  final Widget? trailing;

  /// Narrower than this, the buttons go under the title, so on a phone
  /// they do not squeeze it.
  static const stackBelow = 560.0;

  @override
  Widget build(BuildContext context) {
    final heading = Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
              header: true,
              child: Text(title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  // A TV names the page in its menu already; a heading on it
                  // marks a section, in the size of the rows' names.
                  style: Device.tv
                      ? context.text.titleLarge?.copyWith(fontWeight: FontWeight.w600)
                      : context.text.headlineSmall?.copyWith(fontWeight: FontWeight.w700))),
          // A TV's few hundred pixels of height go to the videos.
          if (subtitle != null && !Device.tv) ...[
            const SizedBox(height: 2),
            Text(subtitle!,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.text.bodyMedium?.copyWith(color: context.colors.onSurfaceVariant)),
          ],
        ]);
    final trailing = this.trailing;
    return Padding(
      padding: EdgeInsets.fromLTRB(
          AppStyle.pagePadding, Device.tv ? 0 : 8, AppStyle.pagePadding, Device.tv ? 8 : 16),
      child: trailing == null
          ? Row(children: [Expanded(child: heading)])
          : LayoutBuilder(
              builder: (context, constraints) =>
                  constraints.maxWidth < stackBelow * textGrowth(context)
                      ? Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                          heading,
                          const SizedBox(height: 4),
                          SingleChildScrollView(
                              key: const PageStorageKey('header-actions'),
                              scrollDirection: Axis.horizontal,
                              child: trailing),
                        ])
                      : HeadingLine(children: [heading, trailing]),
            ),
    );
  }
}

/// The heading of a page opened from another, such as a playlist: a back
/// button, [title] with its lines under it, and [buttons]. On a phone the
/// buttons go on their own lines under the title; on a wider page they
/// sit beside it unless a translation makes them too wide for that.
class BackHeading extends StatelessWidget {
  const BackHeading({super.key, required this.onBack, required this.title, required this.buttons});
  final VoidCallback onBack;
  final Widget title;
  final List<Widget> buttons;

  static const stackBelow = 600.0;

  @override
  Widget build(BuildContext context) {
    final back = IconButton(
        tooltip: keyNames(tr('Back (Alt+←)')), onPressed: onBack, icon: Icon(AppIcons.arrowLeft));
    final heading = Row(children: [
      back,
      const SizedBox(width: 8),
      Expanded(child: Semantics(header: true, child: title))
    ]);
    if (buttons.isEmpty) return heading;
    final wrapped = Wrap(
        spacing: 4,
        runSpacing: 4,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: buttons);
    return LayoutBuilder(
        builder: (context, constraints) => constraints.maxWidth < stackBelow * textGrowth(context)
            ? Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                heading,
                const SizedBox(height: 8),
                Padding(padding: const EdgeInsetsDirectional.only(start: 8), child: wrapped),
              ])
            : HeadingLine(children: [heading, wrapped]));
  }
}

/// A title beside its buttons, bottoms lined up, or the buttons under the
/// title when a translation makes them too wide to leave the title 160
/// pixels beside them. [children] are the title, then the buttons.
class HeadingLine extends MultiChildRenderObjectWidget {
  const HeadingLine({super.key, required super.children}) : assert(children.length == 2);

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderHeadingLine(Directionality.of(context), textGrowth(context));

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderHeadingLine)
        ..direction = Directionality.of(context)
        ..growth = textGrowth(context);
}

class _HeadingParentData extends ContainerBoxParentData<RenderBox> {}

class _RenderHeadingLine extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _HeadingParentData>,
        RenderBoxContainerDefaultsMixin<RenderBox, _HeadingParentData> {
  _RenderHeadingLine(this._direction, this._growth);

  /// The title keeps this much beside the buttons, more with larger text.
  double get _minTitle => 160.0 * _growth;
  double _growth;
  set growth(double value) {
    if (value == _growth) return;
    _growth = value;
    markNeedsLayout();
  }

  static const _gap = 4.0;

  TextDirection _direction;
  set direction(TextDirection value) {
    if (value == _direction) return;
    _direction = value;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _HeadingParentData) child.parentData = _HeadingParentData();
  }

  RenderBox get _title => firstChild!;
  RenderBox get _buttons => lastChild!;

  bool _stacks(double width) => _buttons.getMaxIntrinsicWidth(double.infinity) + _minTitle > width;

  @override
  Size computeDryLayout(BoxConstraints constraints) {
    final width = constraints.maxWidth;
    final buttons = _buttons.getDryLayout(BoxConstraints(maxWidth: width));
    if (_stacks(width)) {
      final title = _title.getDryLayout(BoxConstraints(maxWidth: width));
      return constraints.constrain(Size(width, title.height + _gap + buttons.height));
    }
    final title = _title.getDryLayout(BoxConstraints.tightFor(width: width - buttons.width));
    return constraints
        .constrain(Size(width, title.height > buttons.height ? title.height : buttons.height));
  }

  @override
  void performLayout() {
    final width = constraints.maxWidth;
    _buttons.layout(BoxConstraints(maxWidth: width), parentUsesSize: true);
    final buttons = _buttons.size;
    final ltr = _direction == TextDirection.ltr;
    final titleData = _title.parentData! as _HeadingParentData;
    final buttonsData = _buttons.parentData! as _HeadingParentData;
    if (_stacks(width)) {
      _title.layout(BoxConstraints(maxWidth: width), parentUsesSize: true);
      final title = _title.size;
      titleData.offset = Offset(ltr ? 0 : width - title.width, 0);
      buttonsData.offset = Offset(ltr ? 0 : width - buttons.width, title.height + _gap);
      size = constraints.constrain(Size(width, title.height + _gap + buttons.height));
      return;
    }
    _title.layout(BoxConstraints.tightFor(width: width - buttons.width), parentUsesSize: true);
    final title = _title.size;
    final height = title.height > buttons.height ? title.height : buttons.height;
    titleData.offset = Offset(ltr ? 0 : buttons.width, height - title.height);
    buttonsData.offset = Offset(ltr ? width - buttons.width : 0, height - buttons.height);
    size = constraints.constrain(Size(width, height));
  }

  @override
  double computeMinIntrinsicHeight(double width) =>
      computeDryLayout(BoxConstraints(maxWidth: width)).height;

  @override
  double computeMaxIntrinsicHeight(double width) => computeMinIntrinsicHeight(width);

  @override
  void paint(PaintingContext context, Offset offset) => defaultPaint(context, offset);

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);
}

/// Chips and filters: wrapped over as many lines as they need, or on a TV
/// one line that scrolls sideways as the remote moves along it, as TV apps
/// lay out their filters, so the videos start higher.
class FilterFlow extends StatelessWidget {
  const FilterFlow({super.key, required this.children, this.spacing = 8});
  final List<Widget> children;
  final double spacing;

  @override
  Widget build(BuildContext context) => Device.tv
      ? SingleChildScrollView(
          key: const PageStorageKey('filters'),
          scrollDirection: Axis.horizontal,
          child: Row(children: [
            for (final (i, child) in children.indexed)
              Padding(
                  padding: EdgeInsetsDirectional.only(end: i == children.length - 1 ? 0 : spacing),
                  child: child),
          ]),
        )
      : Wrap(
          spacing: spacing,
          runSpacing: spacing,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: children);
}

String twoDigits(int n) => n.toString().padLeft(2, '0');

String formatPlaybackTime(Duration value) {
  final hours = value.inHours;
  final minutes = twoDigits(value.inMinutes.remainder(60));
  final seconds = twoDigits(value.inSeconds.remainder(60));
  return hours > 0 ? '$hours:$minutes:$seconds' : '${value.inMinutes}:$seconds';
}

/// Like [formatPlaybackTime] but with the minutes always two digits: `01:23`.
String formatClock(Duration d) {
  final h = d.inHours, m = d.inMinutes % 60, s = d.inSeconds % 60;
  return h > 0 ? '$h:${twoDigits(m)}:${twoDigits(s)}' : '${twoDigits(m)}:${twoDigits(s)}';
}

/// `09:05`.
String formatHourMinute(DateTime t) => '${twoDigits(t.hour)}:${twoDigits(t.minute)}';

/// How long ago [date] was, as YouTube puts it under a video: 3 days ago.
String formatAgo(DateTime date, {DateTime? now}) {
  final age = (now ?? DateTime.now()).difference(date);
  final days = age.inDays;
  final (count, one, many) = switch (age) {
    _ when age.inMinutes < 1 => (0, '', ''),
    _ when age.inHours < 1 => (
        age.inMinutes,
        tr('1 minute ago'),
        tr('{0} minutes ago', [age.inMinutes])
      ),
    _ when days < 1 => (age.inHours, tr('1 hour ago'), tr('{0} hours ago', [age.inHours])),
    _ when days < 7 => (days, tr('1 day ago'), tr('{0} days ago', [days])),
    _ when days < 30 => (days ~/ 7, tr('1 week ago'), tr('{0} weeks ago', [days ~/ 7])),
    _ when days < 365 => (days ~/ 30, tr('1 month ago'), tr('{0} months ago', [days ~/ 30])),
    _ => (days ~/ 365, tr('1 year ago'), tr('{0} years ago', [days ~/ 365])),
  };
  if (count == 0) return tr('Just now');
  return count == 1 ? one : many;
}

String formatDate(DateTime date) => tr('{1}/{2}/{0}', [date.year, date.month, date.day]);

/// An exact local start time for an upcoming stream.
String formatScheduledStart(DateTime date) {
  final local = date.toLocal();
  final time = formatHourMinute(local);
  return '${formatDate(local)} $time';
}

/// A dialog body's width: [wanted], or less on a screen too narrow for it
/// (the dialog's own margins and padding take 128).
double dialogWidth(BuildContext context, [double wanted = 420]) =>
    math.max(200.0, math.min(wanted, MediaQuery.sizeOf(context).width - 128));

/// [url] as an http(s) link, or null for anything else, such as a folder
/// path, which `openInExplorer` opens.
Uri? webLink(String url) {
  final uri = Uri.tryParse(url);
  return uri == null || (uri.scheme != 'https' && uri.scheme != 'http') ? null : uri;
}

/// Opens a web link in the default browser.
Future<void> openExternal(String url) async {
  final uri = webLink(url);
  if (uri == null) return;
  if (!Platform.isWindows) return openWithDesktop(uri.toString());
  // rundll32 passes the whole address on; explorer.exe can drop everything
  // after the first '&'.
  await Process.start(
      windowsProgram(r'System32\rundll32.exe'), ['url.dll,FileProtocolHandler', uri.toString()]);
}

Future<void> copyText(BuildContext context, String text, String notice) async {
  await Clipboard.setData(ClipboardData(text: text));
  if (context.mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(notice)));
}

/// A search option chip that opens a menu of its values.
class OptionChip<T> extends StatelessWidget {
  const OptionChip(
      {super.key,
      required this.icon,
      required this.value,
      required this.values,
      required this.label,
      required this.item,
      required this.changed,
      required this.onSelected});
  final IconData icon;
  final T value;
  final List<T> values;
  final String Function(T value) label;
  final String Function(T value) item;
  final bool changed;
  final ValueChanged<T> onSelected;

  @override
  Widget build(BuildContext context) => MenuAnchor(
        animated: !Motion.reduced,
        menuChildren: [
          for (final v in values)
            MenuItemButton(
              leadingIcon: Icon(v == value ? AppIcons.check : null, size: 18),
              onPressed: v == value ? null : () => onSelected(v),
              child: Text(item(v)),
            ),
        ],
        builder: (context, menu, _) => FilterChip(
          avatar: Icon(icon, size: 18, color: chipForeground(context, changed)),
          label: Row(mainAxisSize: MainAxisSize.min, children: [
            Text(label(value)),
            Icon(AppIcons.caretDown, size: 18, color: chipForeground(context, changed))
          ]),
          selected: changed,
          showCheckmark: false,
          onSelected: (_) => menu.isOpen ? menu.close() : menu.open(),
        ),
      );
}

/// The colour of an icon on a chip: the page colour on a selected chip,
/// which is filled with the text colour.
Color chipForeground(BuildContext context, bool selected) {
  final scheme = Theme.of(context).colorScheme;
  return selected ? scheme.surface : scheme.onSurface;
}

/// [text] naming keys as this system's keyboard does: ⌘ and ⌥ on a Mac for
/// Ctrl and Alt.
/// Phones, tablets and TVs: no keyboard shortcuts or right-click to mention.
bool get touchFirst => debugTouchFirst ?? _touchFirst;
final bool _touchFirst = Platform.isAndroid || Platform.isIOS;

/// A phone held either way: a touch screen whose short side is under a
/// tablet's, never a TV, whose screen is as few pixels across but far
/// away. Its watch page is laid out as phone apps do: the player at
/// the top edge, full screen when turned sideways.
bool isPhone(BuildContext context) =>
    touchFirst && !Device.tv && MediaQuery.sizeOf(context).shortestSide < 600;

/// A watch page laid out as a phone's: on a phone, and on a tablet held
/// upright, where the player across the width leaves room for tabs under it.
bool watchesLikePhone(BuildContext context) {
  if (isPhone(context)) return true;
  final size = MediaQuery.sizeOf(context);
  return touchFirst && !Device.tv && size.height > size.width;
}

/// One row of [pickFromSheet]; a null label draws a divider.
typedef SheetChoice<T> = ({T? value, IconData? icon, String? label, bool selected});

/// A phone's menu: [choices] as rows a finger can hit, in a sheet from the
/// bottom of the screen. The picked value, or null when dismissed.
Future<T?> pickFromSheet<T>(BuildContext context, List<SheetChoice<T>> choices, {String? title}) =>
    showModalBottomSheet<T>(
      context: context,
      useSafeArea: true,
      isScrollControlled: true,
      showDragHandle: true,
      constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
      builder: (context) =>
          ListView(shrinkWrap: true, padding: const EdgeInsets.only(bottom: 8), children: [
        if (title != null)
          Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
              child: Text(title, style: Theme.of(context).textTheme.titleMedium)),
        for (final c in choices)
          if (c.label == null)
            const Divider(height: 8)
          else
            ListTile(
              minTileHeight: Device.tv ? TvLayout.focusMin : 52,
              leading: c.icon != null
                  ? Icon(c.icon)
                  : c.selected
                      ? Icon(AppIcons.check)
                      : const SizedBox(width: 24),
              title: Text(c.label!),
              selected: c.selected,
              trailing: c.icon != null && c.selected ? Icon(AppIcons.check) : null,
              onTap: () => Navigator.pop(context, c.value),
            ),
      ]),
    );

/// Whether panels open as a side sheet: a window wide enough to keep the
/// page in view beside one, as wide as the shell's side rail needs. A phone
/// keeps its sheet from the bottom whichever way it is held.
bool opensSideSheet(BuildContext context) =>
    !isPhone(context) && MediaQuery.sizeOf(context).width >= sideSheetBreakpoint;

/// A panel of choices, details or a form: a side sheet from the end edge
/// in a wide window, a dialog in a narrow one. On a phone a sheet that
/// rises only to the bottom of the player, so the video stays in view
/// while it is open. Lay its inside out with [PanelDialog].
Future<T?> showPanel<T>(BuildContext context, WidgetBuilder builder) {
  if (!isPhone(context)) return showSheet<T>(context, builder);
  final size = MediaQuery.sizeOf(context);
  final below = size.height - MediaQuery.paddingOf(context).top - size.width * 9 / 16;
  return showModalBottomSheet<T>(
    context: context,
    useSafeArea: true,
    isScrollControlled: true,
    showDragHandle: true,
    constraints: BoxConstraints(maxHeight: math.max(size.height * 0.5, below)),
    builder: (context) => SheetScope(child: Builder(builder: builder)),
  );
}

/// A panel that stays a dialog on a phone and in a narrow window, and
/// opens as a side sheet in a wide one. Lay its inside out with [PanelDialog].
Future<T?> showSheet<T>(BuildContext context, WidgetBuilder builder) => opensSideSheet(context)
    ? showSideSheet<T>(context, builder)
    : showAppDialog<T>(context: context, builder: builder);

/// The inside of a [showPanel] or [showSheet]: an [AlertDialog] in a
/// dialog; in a sheet the same title, content and buttons laid out down it.
/// [scrollable] scrolls the dialog's title and content together, and the
/// content alone in a sheet.
class PanelDialog extends StatelessWidget {
  const PanelDialog(
      {super.key,
      required this.title,
      required this.content,
      this.actions = const [],
      this.scrollable = false});
  final Widget title;
  final Widget content;
  final List<Widget> actions;
  final bool scrollable;

  @override
  Widget build(BuildContext context) {
    if (!inSheet(context)) {
      return AlertDialog(scrollable: scrollable, title: title, content: content, actions: actions);
    }
    final theme = Theme.of(context);
    final body = scrollable ? SingleChildScrollView(child: content) : content;
    final buttons = actions.isEmpty
        ? null
        : OverflowBar(alignment: MainAxisAlignment.end, spacing: 8, children: actions);
    if (isPhone(context)) {
      return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 12),
              child: DefaultTextStyle.merge(style: theme.textTheme.titleLarge, child: title),
            ),
            Flexible(
                child: Padding(padding: const EdgeInsets.symmetric(horizontal: 24), child: body)),
            if (buttons != null)
              Padding(padding: const EdgeInsets.fromLTRB(16, 8, 16, 8), child: buttons),
          ]);
    }
    // A side sheet: the title with a close button at the top, the buttons
    // along the bottom under a hairline.
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(24, 12, 12, 8),
        child: Row(children: [
          Expanded(child: DefaultTextStyle.merge(style: theme.textTheme.titleLarge, child: title)),
          IconButton(
              tooltip: tr('Close'),
              onPressed: () => Navigator.of(context).maybePop(),
              icon: Icon(AppIcons.x)),
        ]),
      ),
      Expanded(
          child:
              Padding(padding: const EdgeInsetsDirectional.symmetric(horizontal: 24), child: body)),
      if (buttons != null) ...[
        const Divider(height: 1),
        Padding(padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 16, 8), child: buttons),
      ],
    ]);
  }
}

/// Lets tests lay pages out as on a touch screen.
@visibleForTesting
bool? debugTouchFirst;

String keyNames(String text) => Platform.isMacOS
    ? text
        .replaceAll('Ctrl + ', '⌘ + ')
        .replaceAll('Ctrl+', '⌘')
        .replaceAll('Alt + ', '⌥ + ')
        .replaceAll('Alt+', '⌥')
    : text;

/// How much larger than usual the reader has made text, from 1 to 2:
/// layouts that switch at a width switch that much sooner.
double textGrowth(BuildContext context) =>
    (MediaQuery.textScalerOf(context).scale(14) / 14).clamp(1.0, 2.0);
