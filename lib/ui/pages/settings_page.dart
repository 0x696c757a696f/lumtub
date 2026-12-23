import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../app/app_controller.dart';
import '../../device.dart';
import '../../l10n/l10n.dart';
import '../../skins/skin.dart' show contrastRatio;
import '../../widgets/settings_section.dart';
import '../../widgets/settings_tiles.dart';
import '../app_icons.dart';
import '../common.dart';
import '../skin_paint.dart';
import '../theme.dart';
import '../update_notice.dart';
import 'account_settings.dart';
import 'channel_page.dart' show ChannelAvatar;
import 'settings_sections.dart';

void openSettingsCategory(
    BuildContext context, AppController controller, SettingsCategory category) {
  Navigator.of(context).push(MaterialPageRoute<void>(
    builder: (_) => Scaffold(
      appBar: SkinAppBar(AppBar(title: Text(category.title))),
      body: CategoryRows(controller: controller, category: category),
    ),
  ));
}

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key, required this.controller, this.initial = SettingsCategory.play});
  final AppController controller;
  final SettingsCategory initial;

  /// Page width from which the groups and their rows sit side by side.
  static const double wideWidth = 720;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  late SettingsCategory _selected = widget.initial;
  final _search = TextEditingController();
  String _query = '';

  /// On the chosen group's row, so a page opened at a group far down the
  /// list shows that row.
  final _chosenRow = GlobalKey();

  AppController get _controller => widget.controller;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final row = _chosenRow.currentContext;
      if (row != null) unawaited(Scrollable.ensureVisible(row, alignment: 0.5));
    });
  }

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  void _setQuery(String text) => setState(() => _query = text.trim().toLowerCase());

  void _clearSearch() {
    _search.clear();
    _setQuery('');
  }

  void _choose(SettingsCategory category, {required bool wide}) {
    if (!wide) {
      openSettingsCategory(context, _controller, category);
      return;
    }
    _search.clear();
    setState(() {
      _selected = category;
      _query = '';
    });
  }

  Future<void> _signOut() async {
    final forget = await confirmSignOut(
      context,
      title: tr('Sign out?'),
      content: tr(
          'The sign-ins saved on this device will be deleted. Subscriptions and playlists stay on this device.'),
    );
    if (forget == null) return;
    _controller.webSignIn?.signOut();
    if (_controller.account?.signedIn ?? false) await _controller.account?.signOut();
    if (forget) _controller.account?.forgetSynced();
  }

  Widget _searchBox({required bool wide}) {
    final side = wide ? Space.m : SettingsLayout.gutter(MediaQuery.sizeOf(context).width);
    return Padding(
      padding: EdgeInsetsDirectional.fromSTEB(side, Space.s, side, Space.l),
      child: LeavesByKeys(
        child: TextField(
          controller: _search,
          onChanged: _setQuery,
          decoration: InputDecoration(
            isDense: true,
            filled: true,
            fillColor: context.colors.onInverseSurface,
            hintText: tr('Search settings'),
            prefixIcon: Icon(AppIcons.magnifyingGlass, size: 20),
            suffixIcon: _query.isEmpty
                ? null
                : IconButton(
                    tooltip: tr('Clear'),
                    icon: Icon(AppIcons.x, size: 18),
                    onPressed: _clearSearch),
            border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(50), borderSide: BorderSide.none),
          ),
        ),
      ),
    );
  }

  /// The list of groups beside the chosen group's rows: short rows under
  /// the three headings, the chosen one marked.
  Widget _groupPane() => ListenableBuilder(
        listenable: Listenable.merge([_controller, _controller.account]),
        builder: (context, _) {
          final signedIn = _controller.account?.active ?? false;
          // Some twenty short rows: built whole, so the chosen one can be
          // brought into view wherever it stands.
          return SingleChildScrollView(
              padding: const EdgeInsets.only(bottom: Space.xl),
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                // Typing with a remote is slow, and the groups are few enough
                // to walk through, so a TV has no search box here.
                if (!Device.tv) _searchBox(wide: true),
                for (final block in SettingsBlock.values) ...[
                  Padding(
                    padding: EdgeInsetsDirectional.fromSTEB(Space.xl,
                        block.index > 0 ? Space.l : (Device.tv ? Space.m : 0), Space.l, Space.xs),
                    child: Semantics(
                      header: true,
                      child: Text(block.title,
                          style: context.text.labelMedium
                              ?.copyWith(color: context.colors.onSurfaceVariant)),
                    ),
                  ),
                  for (final category in block.categories)
                    _GroupRow(
                      key: category == _selected ? _chosenRow : null,
                      category: category,
                      chosen: _query.isEmpty && category == _selected,
                      controller: _controller,
                      onChosen: () => _choose(category, wide: true),
                    ),
                  if (block == SettingsBlock.youtube && signedIn)
                    _GroupRow.action(
                        icon: AppIcons.signOut, title: tr('Sign out'), onChosen: _signOut),
                ],
              ]));
        },
      );

  /// The groups as the whole page of a phone: each heading over one card
  /// of groups, which open as pages of their own.
  Widget _groupPage() => ListenableBuilder(
        listenable: Listenable.merge([_controller, _controller.account]),
        builder: (context, _) {
          if (_query.isNotEmpty) {
            return ListView(
                padding: const EdgeInsets.only(bottom: Space.xl),
                children: [_searchBox(wide: false), ..._matches(context)]);
          }
          final signedIn = _controller.account?.active ?? false;
          return ListView(padding: const EdgeInsets.only(bottom: Space.xl), children: [
            _searchBox(wide: false),
            SettingsColumn(
              child: _AccountCard(
                  controller: _controller,
                  onChosen: () => _choose(SettingsCategory.account, wide: false)),
            ),
            for (final block in SettingsBlock.values)
              SettingsColumn(
                child: SettingsSection(
                  heading: block.title,
                  inset: SettingsLayout.patchInset,
                  children: [
                    for (final category in block.categories)
                      // The account stands at the top of the page.
                      if (category != SettingsCategory.account)
                        _GroupTile(
                          category: category,
                          controller: _controller,
                          onChosen: () => _choose(category, wide: false),
                        ),
                    if (block == SettingsBlock.youtube && signedIn)
                      NormalItem(
                        leading: _IconPatch(icon: AppIcons.signOut),
                        title: tr('Sign out'),
                        onTap: _signOut,
                      ),
                  ],
                ),
              ),
          ]);
        },
      );

  /// What the search found: the rows of each group in a card under the
  /// group's name.
  ///
  /// Every row of every group is asked once per change of the query, some
  /// two hundred short strings.
  List<Widget> _matches(BuildContext context) {
    final found = <Widget>[];
    for (final category in SettingsCategory.values) {
      final wholeGroup = category.title.toLowerCase().contains(_query);
      final rows = [
        for (final entry in settingEntries(category, _controller))
          if (wholeGroup || entry.matches(_query)) entry.builder(context),
      ];
      if (rows.isEmpty) continue;
      found.add(SettingsColumn(
          child: SettingsSection(
              heading: category.title, inset: SettingsLayout.textInset, children: rows)));
    }
    if (found.isNotEmpty) return found;
    return [
      Padding(
        padding: const EdgeInsets.all(Space.xxl),
        child: Center(
            child:
                Text(tr('No matching settings'), style: TextStyle(color: context.colors.outline))),
      ),
    ];
  }

  Widget _rightPane() {
    if (_query.isEmpty) {
      return CategoryRows(controller: _controller, category: _selected, titled: true);
    }
    return ListenableBuilder(
      listenable: _controller,
      builder: (context, _) =>
          ListView(padding: const EdgeInsets.only(top: Space.l), children: _matches(context)),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
        builder: (context, constraints) {
          final wide = constraints.maxWidth >= SettingsPage.wideWidth;
          if (!wide) return _groupPage();
          final pane = Device.tv
              ? constraints.maxWidth * 0.3
              : SettingsLayout.paneWidth * textGrowth(context).clamp(1.0, 1.4);
          return Row(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            SizedBox(width: pane, child: _groupPane()),
            VerticalDivider(width: 1, thickness: 1, color: context.colors.outlineVariant),
            Expanded(child: _rightPane()),
          ]);
        },
      );
}

/// A group in the list beside its rows: its icon and name on one short
/// line, on the chosen colour when its rows are showing.
class _GroupRow extends StatelessWidget {
  const _GroupRow(
      {super.key,
      required SettingsCategory this.category,
      required this.chosen,
      required AppController this.controller,
      required this.onChosen})
      : icon = null,
        title = null;

  /// A row that acts instead of showing a group, such as 退出登录.
  const _GroupRow.action(
      {required IconData this.icon, required String this.title, required this.onChosen})
      : category = null,
        controller = null,
        chosen = false;

  final SettingsCategory? category;
  final AppController? controller;
  final IconData? icon;
  final String? title;
  final bool chosen;
  final VoidCallback onChosen;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final category = this.category;
    final controller = this.controller;
    final color = chosen ? colors.onSecondaryContainer : colors.onSurface;
    Widget mark = Icon(icon ?? category!.icon,
        size: 20, color: chosen ? colors.onSecondaryContainer : colors.onSurfaceVariant);
    if (category == SettingsCategory.about && controller != null) {
      mark = UpdateDot(controller: controller, child: mark);
    }
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: 1),
      child: ListTile(
        dense: true,
        visualDensity: Device.tv ? VisualDensity.standard : const VisualDensity(vertical: -2),
        minTileHeight: Device.tv ? 56 : 40,
        horizontalTitleGap: Space.m,
        contentPadding: const EdgeInsets.symmetric(horizontal: Space.m),
        selected: chosen,
        // On a TV the remote moves through the groups, and the group in
        // focus shows its rows beside it, so OK is only needed to step
        // into them.
        onFocusChange: Device.tv && category != null
            ? (focused) {
                if (focused && !chosen) onChosen();
              }
            : null,
        leading: mark,
        title: Text(title ?? category!.title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: context.text.bodyMedium
                ?.copyWith(color: color, fontWeight: chosen ? FontWeight.w600 : FontWeight.w500)),
        onTap: onChosen,
      ),
    );
  }
}

/// A group's icon on a small patch tinted with the skin's accent, as the
/// groups show on a phone. The icon keeps 3:1 against its patch (WCAG
/// 1.4.11): where the accent is too close to the ground, it is drawn in
/// the text colour.
class _IconPatch extends StatelessWidget {
  const _IconPatch({required this.icon});
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final ground = Color.alphaBlend(colors.primary.withValues(alpha: 0.14), colors.surface);
    final mark = contrastRatio(colors.primary, ground) >= 3 ? colors.primary : colors.onSurface;
    return DecoratedBox(
      decoration: BoxDecoration(
          color: ground, borderRadius: const BorderRadius.all(Radius.circular(Radii.xl))),
      child: SizedBox.square(dimension: 36, child: Icon(icon, size: 20, color: mark)),
    );
  }
}

/// The account at the top of a phone's settings: the picture and name of
/// who is signed in, or the way to sign in. It opens the account's group.
class _AccountCard extends StatelessWidget {
  const _AccountCard({required this.controller, required this.onChosen});
  final AppController controller;
  final VoidCallback onChosen;

  @override
  Widget build(BuildContext context) {
    final account = controller.account;
    final name = account?.accountName;
    final signedIn = (account?.active ?? false) && name != null && name.isNotEmpty;
    final colors = context.colors;
    return DecoratedBox(
      decoration: settingsCardDecoration(context),
      child: ClipRRect(
        borderRadius: settingsCardRadius(context),
        child: Material(
          type: MaterialType.transparency,
          child: ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: Space.l, vertical: Space.s),
            horizontalTitleGap: Space.l,
            leading: signedIn
                ? ChannelAvatar(name: name, radius: 24, image: account?.accountAvatar)
                : CircleAvatar(
                    radius: 24,
                    backgroundColor:
                        Color.alphaBlend(colors.primary.withValues(alpha: 0.14), colors.surface),
                    child: Icon(AppIcons.userCircle, size: 26, color: colors.onSurface)),
            title: Text(signedIn ? name : SettingsCategory.account.title,
                maxLines: 1, overflow: TextOverflow.ellipsis, style: context.text.titleMedium),
            subtitle: Text(
                signedIn ? SettingsCategory.account.title : SettingsCategory.account.subtitle,
                style: context.text.bodySmall?.copyWith(height: 1.4, color: colors.outline)),
            trailing: const RowCaret(),
            onTap: onChosen,
          ),
        ),
      ),
    );
  }
}

/// A group in a phone's list: its icon on a patch, its name, what it
/// holds, and the caret of a row that opens a page.
class _GroupTile extends StatelessWidget {
  const _GroupTile({required this.category, required this.controller, required this.onChosen});
  final SettingsCategory category;
  final AppController controller;
  final VoidCallback onChosen;

  @override
  Widget build(BuildContext context) {
    Widget patch = _IconPatch(icon: category.icon);
    if (category == SettingsCategory.about) {
      patch = UpdateDot(controller: controller, child: patch);
    }
    return NormalItem(
      leading: patch,
      title: category.title,
      subtitle: Device.tv ? null : category.subtitle,
      page: true,
      onTap: onChosen,
    );
  }
}

/// The rows of one group in their sections. With [titled] the group's
/// name and what it holds stand above them, as beside the list of groups;
/// a page of its own names the group in its bar.
class CategoryRows extends StatelessWidget {
  const CategoryRows(
      {super.key, required this.controller, required this.category, this.titled = false});
  final AppController controller;
  final SettingsCategory category;
  final bool titled;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: controller,
        builder: (context, _) {
          final sections = settingSections(category, controller);
          final lead = titled ? 1 : 0;
          return ListView.builder(
            // One list per group, so a group opens at its top.
            key: ValueKey(category),
            padding: EdgeInsets.only(top: titled ? Space.l : Space.m, bottom: Space.xl),
            itemCount: sections.length + lead,
            itemBuilder: (context, i) {
              if (i < lead) return _GroupTitle(category: category);
              final section = sections[i - lead];
              return SettingsColumn(
                // Sections without a name of their own sit closer to the
                // one above.
                bottom: i - lead + 1 < sections.length && sections[i - lead + 1].heading == null
                    ? Space.m
                    : Space.xl,
                child: section.bare
                    ? Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        mainAxisSize: MainAxisSize.min,
                        children: [for (final entry in section.entries) entry.builder(context)])
                    : SettingsSection(
                        heading: section.heading,
                        inset: SettingsLayout.textInset,
                        children: [for (final entry in section.entries) entry.builder(context)],
                      ),
              );
            },
          );
        },
      );
}

/// The chosen group's name and what it holds, above its rows.
class _GroupTitle extends StatelessWidget {
  const _GroupTitle({required this.category});
  final SettingsCategory category;

  @override
  Widget build(BuildContext context) => SettingsColumn(
        bottom: Space.l,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.xs),
          child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Semantics(
                  header: true,
                  child: Text(category.title,
                      style: Device.tv
                          ? context.text.titleLarge
                          : context.text.headlineSmall?.copyWith(fontWeight: FontWeight.w700)),
                ),
                if (!Device.tv) ...[
                  const SizedBox(height: Space.xxs),
                  Text(category.subtitle,
                      style: context.text.bodyMedium
                          ?.copyWith(color: context.colors.onSurfaceVariant)),
                ],
              ]),
        ),
      );
}
