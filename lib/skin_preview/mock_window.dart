import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../device.dart';
import '../skins/skin.dart';
import '../ui/app_icons.dart';
import '../ui/skin_chrome.dart';
import '../ui/skin_paint.dart';
import '../ui/theme.dart';
import 'mock_tv.dart';

/// Where the preview window is shown: its size and how Lumtub lays it out.
enum PreviewDevice {
  desktop('Desktop', 'desktop', Size(1280, 800)),
  tablet('Tablet', 'tablet', Size(1180, 820)),
  phone('Phone', 'mobile', Size(390, 844)),
  // A TV lays out 960 × 540 logical pixels, a 1080p picture at a pixel
  // ratio of 2 (docs/TV.md).
  tv('TV', 'tv', Size(960, 540));

  const PreviewDevice(this.label, this.formFactor, this.size);
  final String label;

  /// The skin's `device` override key (Skin.formFactor).
  final String formFactor;
  final Size size;
}

enum PreviewPage { home, watch }

/// Lumtub's window with made-up videos, drawn with the app's own skin
/// widgets: title bar, menu bar, rail, tabs, backdrop, buttons and chips.
class MockWindow extends StatefulWidget {
  const MockWindow({super.key, required this.skin, required this.device, required this.page});
  final Skin skin;
  final PreviewDevice device;
  final PreviewPage page;

  @override
  State<MockWindow> createState() => _MockWindowState();
}

class _MockWindowState extends State<MockWindow> {
  var _place = 0;
  late var _page = widget.page;

  @override
  void didUpdateWidget(MockWindow old) {
    super.didUpdateWidget(old);
    if (old.page != widget.page) _page = widget.page;
  }

  static final _destinations = <(IconData, IconData, String)>[
    (AppIcons.house, AppIcons.houseFill, 'Home'),
    (AppIcons.compass, AppIcons.compassFill, 'Explore'),
    (AppIcons.stack, AppIcons.stackFill, 'Subscriptions'),
    (AppIcons.clockCounterClockwise, AppIcons.clockCounterClockwiseFill, 'History'),
    (AppIcons.filmReel, AppIcons.filmReelFill, 'Playlist'),
    (AppIcons.arrowCircleDown, AppIcons.arrowCircleDownFill, 'Downloads'),
  ];

  static final _phoneDestinations = <(IconData, IconData, String)>[
    (AppIcons.house, AppIcons.houseFill, 'Home'),
    (AppIcons.compass, AppIcons.compassFill, 'Explore'),
    (AppIcons.stack, AppIcons.stackFill, 'Subscriptions'),
    (AppIcons.filmReel, AppIcons.filmReelFill, 'Library'),
  ];

  void _go(int i) => setState(() {
        _place = i;
        _page = PreviewPage.home;
      });

  @override
  Widget build(BuildContext context) {
    final skin = widget.skin;
    if (widget.device == PreviewDevice.tv) {
      return MockTv(skin: skin, videos: _videos, watching: _page == PreviewPage.watch);
    }
    final phone = widget.device == PreviewDevice.phone;
    final desktop = widget.device == PreviewDevice.desktop;
    final page = ColoredBox(
      color: Theme.of(context).scaffoldBackgroundColor,
      child: _page == PreviewPage.home
          ? _Home(onOpen: () => setState(() => _page = PreviewPage.watch), narrow: phone)
          : _Watch(narrow: phone),
    );
    final menus = [
      SkinMenu('File', [SkinMenuEntry('Open link…', () {}), SkinMenuEntry('Quit', () {})]),
      SkinMenu('View', [
        SkinMenuEntry('Home', () => _go(0)),
        SkinMenuEntry('Explore', () => _go(1)),
        SkinMenuEntry('Full screen', () {},
            shortcut: const SingleActivator(LogicalKeyboardKey.f11)),
      ]),
      SkinMenu('Help', [SkinMenuEntry('About Lumtub', () {})]),
    ];
    final title = skin.titleBar;
    final menuBar = skin.menuBar;
    Widget body;
    if (phone) {
      final tabs = skin.tabs;
      final bar = tabs == null
          ? NavigationBar(selectedIndex: _place, onDestinationSelected: _go, destinations: [
              for (final d in _phoneDestinations)
                NavigationDestination(icon: Icon(d.$1), selectedIcon: Icon(d.$2), label: d.$3),
            ])
          : SkinTabBar(
              tabs: tabs, destinations: _phoneDestinations, selected: _place, onSelected: _go);
      body = Column(children: [
        if (tabs != null && tabs.top) bar,
        const _TopBar(),
        Expanded(child: page),
        if (tabs == null || !tabs.top) bar,
      ]);
    } else {
      final rail = skin.drawsRail
          ? SkinRail(skin: skin, destinations: _destinations, selected: _place, onSelected: _go)
          : NavigationRail(
              selectedIndex: _place,
              onDestinationSelected: _go,
              labelType: NavigationRailLabelType.all,
              destinations: [
                  for (final d in _destinations)
                    NavigationRailDestination(
                        icon: Icon(d.$1), selectedIcon: Icon(d.$2), label: Text(d.$3)),
                ]);
      body = Row(children: [
        rail,
        Expanded(child: Column(children: [const _TopBar(), Expanded(child: page)])),
      ]);
    }
    return SkinBackdrop(
      skin: skin,
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        if (desktop && menuBar != null && menuBar.top) SkinMenuBarView(bar: menuBar, menus: menus),
        if (desktop && title != null) SkinTitleBarView(bar: title, title: 'Lumtub'),
        if (desktop && menuBar != null && !menuBar.top)
          SkinMenuBarView(bar: menuBar, menus: menus, clock: menuBar.clock),
        Expanded(child: body),
        if (desktop && skin.statusBar != null) const _StatusBar(),
      ]),
    );
  }
}

class _TopBar extends StatelessWidget {
  const _TopBar();

  @override
  Widget build(BuildContext context) {
    final skin = context.skin;
    final text = skin?.topBar == null ? null : skin?.topBarText;
    final bar = Container(
      height: AppStyle.topBarHeight,
      padding: const EdgeInsets.symmetric(horizontal: Space.l),
      decoration: skin?.topBar != null
          ? SurfaceDecoration.of(context, skin!.topBar!)
          : BoxDecoration(color: context.tones.chrome),
      child: Row(children: [
        if (skin != null) SkinWordmark(skin: skin, name: 'Lumtub'),
        const SizedBox(width: Space.l),
        Expanded(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 560),
              child: const SizedBox(
                height: 40,
                child: TextField(
                  decoration: InputDecoration(
                      hintText: 'Search', prefixIcon: Icon(Icons.search, size: 20), isDense: true),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(width: Space.s),
        IconButton(onPressed: () {}, tooltip: 'Notifications', icon: Icon(AppIcons.bell)),
        IconButton(onPressed: () {}, tooltip: 'Settings', icon: Icon(AppIcons.gear)),
      ]),
    );
    if (text == null) return bar;
    return IconTheme.merge(
        data: IconThemeData(color: text),
        child: DefaultTextStyle.merge(style: TextStyle(color: text), child: bar));
  }
}

class _StatusBar extends StatelessWidget {
  const _StatusBar();

  @override
  Widget build(BuildContext context) {
    final skin = context.skin!;
    return Container(
      height: 26,
      padding: const EdgeInsets.symmetric(horizontal: Space.l),
      alignment: AlignmentDirectional.centerStart,
      decoration: SurfaceDecoration.of(context, skin.statusBar!),
      child: Text('libmpv 0.41  ·  Ready',
          style: TextStyle(
              color: skin.statusBarText ?? context.colors.outline,
              fontSize: 12,
              fontFamily: skin.monoFont)),
    );
  }
}

/// Made-up videos: a title, a channel, a length and two colours for the
/// picture.
const _videos = [
  ('Walking the old harbour at dawn, no talking', 'Slow City', '42:17', 0xff2f6f8f, 0xfff2b880),
  ('How a mechanical watch keeps time', 'Small Machines', '18:05', 0xff3d3d3d, 0xffc9a15b),
  ('Rain on a tin roof, 3 hours', 'Quiet Rooms', '3:00:00', 0xff27403a, 0xff8fb3a1),
  ('Building a bookshelf from one board', 'Workbench', '24:48', 0xff6b4a2f, 0xffe7c9a0),
  ('The night sky over the desert, time-lapse', 'Far Out', '9:12', 0xff0f1638, 0xff6a5acd),
  ('Ten minute bread for busy mornings', 'Plain Kitchen', '10:31', 0xffb5652b, 0xfff6e3c5),
  ('A train ride through the mountains', 'Window Seat', '1:12:40', 0xff3b5d3a, 0xffd8e2dc),
  ('Learning the piano at forty: month one', 'Late Keys', '15:22', 0xff222222, 0xfff0f0f0),
  ('Fixing a forty-year-old radio', 'Valve Shop', '31:09', 0xff5a3e36, 0xffe0a96d),
  ('Snow falling in a quiet forest', 'Quiet Rooms', '1:00:00', 0xff9fb6c8, 0xffffffff),
  ('Street food tour of a night market', 'Hungry Maps', '27:54', 0xff7a1f1f, 0xffffc857),
  ('Origami crane, step by step', 'Paper Hands', '6:40', 0xffd94f70, 0xfffde2e4),
];

const _chips = ['All', 'Music', 'Travel', 'Cooking', 'Live', 'Recently uploaded'];

class _Home extends StatefulWidget {
  const _Home({required this.onOpen, required this.narrow});
  final VoidCallback onOpen;
  final bool narrow;

  @override
  State<_Home> createState() => _HomeState();
}

class _HomeState extends State<_Home> {
  var _chip = 0;

  @override
  Widget build(BuildContext context) {
    final pad = widget.narrow ? Space.m : Space.xl;
    return CustomScrollView(slivers: [
      SliverToBoxAdapter(
        child: SizedBox(
          height: 56,
          child: ListView.separated(
            padding: EdgeInsets.symmetric(horizontal: pad, vertical: Space.s + 2),
            scrollDirection: Axis.horizontal,
            itemCount: _chips.length,
            separatorBuilder: (_, __) => const SizedBox(width: Space.s),
            itemBuilder: (_, i) => ChoiceChip(
                label: Text(_chips[i]),
                selected: i == _chip,
                showCheckmark: false,
                onSelected: (_) => setState(() => _chip = i)),
          ),
        ),
      ),
      SliverPadding(
        padding: EdgeInsets.fromLTRB(pad, Space.s, pad, Space.xl),
        sliver: SliverLayoutBuilder(builder: (context, constraints) {
          final skin = context.skin;
          final inner = skin?.videoCard == null ? 0.0 : skin!.videoCardPadding;
          final most = widget.narrow ? 600.0 : (Device.tv ? 420.0 : 340.0);
          final width = constraints.crossAxisExtent;
          final columns = ((width + Space.l) / (most + Space.l)).ceil().clamp(1, 8);
          final card = (width - Space.l * (columns - 1)) / columns;
          // The picture, then two lines of title and one of channel.
          final words = MediaQuery.textScalerOf(context).scale(Device.tv ? 80 : 64);
          return SliverGrid(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                crossAxisCount: columns,
                mainAxisSpacing: Space.l,
                crossAxisSpacing: Space.l,
                mainAxisExtent: (card - inner * 2) * 9 / 16 + words + inner * 2 + Space.s),
            delegate: SliverChildBuilderDelegate(
                (_, i) => _Card(video: _videos[i % _videos.length], onTap: widget.onOpen),
                childCount: 12),
          );
        }),
      ),
    ]);
  }
}

class _Thumbnail extends StatelessWidget {
  const _Thumbnail({required this.video, this.badge = true});
  final (String, String, String, int, int) video;
  final bool badge;

  @override
  Widget build(BuildContext context) {
    final skin = context.skin;
    return ClipRRect(
      borderRadius: context.thumbnailRadius,
      child: AspectRatio(
        aspectRatio: 16 / 9,
        child: Stack(fit: StackFit.expand, children: [
          DecoratedBox(
              decoration: BoxDecoration(
                  gradient: LinearGradient(
                      begin: Alignment.topLeft,
                      end: Alignment.bottomRight,
                      colors: [Color(video.$4), Color(video.$5)]))),
          if (badge)
            Positioned(
              right: 6,
              bottom: 6,
              child: SkinBox(
                surface: skin?.durationBadge,
                radius: 4,
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 2),
                  decoration: skin?.durationBadge == null
                      ? BoxDecoration(
                          color: Colors.black.withValues(alpha: 0.75),
                          borderRadius: BorderRadius.circular(4))
                      : null,
                  child: Text(video.$3,
                      style: TextStyle(
                          color: skin?.durationText ?? Colors.white,
                          fontSize: 12,
                          fontWeight: FontWeight.w600,
                          fontFamily: skin?.monoFont)),
                ),
              ),
            ),
        ]),
      ),
    );
  }
}

class _Card extends StatefulWidget {
  const _Card({required this.video, required this.onTap});
  final (String, String, String, int, int) video;
  final VoidCallback onTap;

  @override
  State<_Card> createState() => _CardState();
}

class _CardState extends State<_Card> {
  var _hovered = false;
  var _pressed = false;

  @override
  Widget build(BuildContext context) {
    final skin = context.skin;
    final text = Theme.of(context).textTheme;
    final colors = context.colors;
    final surface = skin?.videoCard?.forState(hovered: _hovered, pressed: _pressed);
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTapDown: (_) => setState(() => _pressed = true),
        onTapCancel: () => setState(() => _pressed = false),
        onTapUp: (_) => setState(() => _pressed = false),
        onTap: widget.onTap,
        child: SkinBox(
          surface: surface,
          radius: context.cardRadius.topLeft.x,
          padding: EdgeInsets.all(skin?.videoCard == null ? 0 : skin!.videoCardPadding),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            _Thumbnail(video: widget.video),
            const SizedBox(height: Space.s),
            Text(widget.video.$1,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: text.titleSmall?.copyWith(fontSize: Device.tv ? 18 : 14)),
            const SizedBox(height: Space.xs),
            Text('${widget.video.$2}  ·  12K views  ·  3 days ago',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
          ]),
        ),
      ),
    );
  }
}

class _Watch extends StatelessWidget {
  const _Watch({required this.narrow});
  final bool narrow;

  @override
  Widget build(BuildContext context) {
    final skin = context.skin;
    final colors = context.colors;
    final text = Theme.of(context).textTheme;
    const video = (
      'Walking the old harbour at dawn, no talking',
      'Slow City',
      '42:17',
      0xff2f6f8f,
      0xfff2b880
    );
    final main = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Stack(children: [
        const _Thumbnail(video: video, badge: false),
        Positioned(
          left: 0,
          right: 0,
          bottom: 0,
          child: Container(
            padding: const EdgeInsets.fromLTRB(12, 24, 12, 8),
            decoration: BoxDecoration(
                gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Colors.transparent, Colors.black.withValues(alpha: 0.6)])),
            child: Column(children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(2),
                child: LinearProgressIndicator(
                    value: 0.36,
                    minHeight: 4,
                    color: colors.primary,
                    backgroundColor: Colors.white24),
              ),
              const SizedBox(height: 6),
              const Row(children: [
                Icon(Icons.pause, color: Colors.white),
                SizedBox(width: 8),
                Text('15:12 / 42:17', style: TextStyle(color: Colors.white, fontSize: 13)),
                Spacer(),
                Icon(Icons.subtitles_outlined, color: Colors.white),
                SizedBox(width: 12),
                Icon(Icons.fullscreen, color: Colors.white),
              ]),
            ]),
          ),
        ),
      ]),
      const SizedBox(height: Space.m),
      Text(video.$1, style: text.titleLarge),
      const SizedBox(height: Space.m),
      Wrap(
        spacing: Space.s,
        runSpacing: Space.s,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          CircleAvatar(
              radius: 18,
              backgroundColor: colors.primaryContainer,
              child: Text('S', style: TextStyle(color: colors.onPrimaryContainer))),
          Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(video.$2, style: text.titleSmall),
                Text('284K subscribers',
                    style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
              ]),
          const SizedBox(width: Space.s),
          FilledButton(onPressed: () {}, child: const Text('Subscribe')),
          OutlinedButton.icon(
              onPressed: () {}, icon: Icon(AppIcons.thumbsUp, size: 18), label: const Text('2.1K')),
          OutlinedButton(onPressed: () {}, child: const Text('Save')),
          TextButton(onPressed: () {}, child: const Text('Download')),
        ],
      ),
      const SizedBox(height: Space.m),
      _Panel(
          child: Text(
              '86K views  ·  3 days ago\nThe harbour before the boats go out: gulls, ropes, the first '
              'light on the water. Filmed in one take.',
              style: text.bodyMedium)),
    ]);
    final upNext = Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text('Up next', style: text.titleMedium),
      const SizedBox(height: Space.s),
      for (final v in _videos.skip(1).take(6))
        Padding(
          padding: const EdgeInsets.only(bottom: Space.s),
          child: SkinBox(
            surface: skin?.videoCard,
            radius: context.cardRadius.topLeft.x,
            padding: EdgeInsets.all(skin?.videoCard == null ? 0 : skin!.videoCardPadding / 2),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              SizedBox(width: 150, child: _Thumbnail(video: v)),
              const SizedBox(width: Space.s),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(v.$1, maxLines: 2, overflow: TextOverflow.ellipsis, style: text.titleSmall),
                  const SizedBox(height: 2),
                  Text(v.$2, style: text.bodySmall?.copyWith(color: colors.onSurfaceVariant)),
                ]),
              ),
            ]),
          ),
        ),
    ]);
    final menu = _Panel(
      width: 220,
      padding: const EdgeInsets.symmetric(vertical: Space.xs),
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        for (final (icon, label) in [
          (Icons.playlist_play, 'Play next'),
          (Icons.queue, 'Add to play queue'),
          (Icons.do_not_disturb_on_outlined, "Don't recommend this channel"),
          (Icons.block, 'Block this channel'),
        ])
          ListTile(dense: true, leading: Icon(icon, size: 20), title: Text(label), onTap: () {}),
      ]),
    );
    return SingleChildScrollView(
      padding: EdgeInsets.all(narrow ? Space.m : Space.xl),
      child: narrow
          ? Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              main,
              const SizedBox(height: Space.xl),
              upNext,
            ])
          : Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Expanded(child: main),
              const SizedBox(width: Space.xl),
              SizedBox(
                width: Device.tv ? 480 : 380,
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  upNext,
                  const SizedBox(height: Space.l),
                  Text('A menu', style: text.labelMedium),
                  const SizedBox(height: Space.xs),
                  menu,
                ]),
              ),
            ]),
    );
  }
}

/// A panel as dialogs, menus and the description show it: the skin's
/// `cards.panel`, else the theme's card.
class _Panel extends StatelessWidget {
  const _Panel({required this.child, this.width, this.padding});
  final Widget child;
  final double? width;
  final EdgeInsetsGeometry? padding;

  @override
  Widget build(BuildContext context) {
    final panel = context.skin?.panel;
    final inner = SizedBox(
        width: width,
        child: Padding(padding: padding ?? const EdgeInsets.all(Space.m), child: child));
    if (panel == null) return Card(child: inner);
    return SkinBox(surface: panel, radius: context.cardRadius.topLeft.x, child: inner);
  }
}
