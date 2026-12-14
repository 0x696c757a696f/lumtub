import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/device.dart';
import 'package:lumtub/skins/jsonc.dart';
import 'package:lumtub/skins/skin.dart';
import 'package:lumtub/ui/notifications_panel.dart';
import 'package:lumtub/ui/side_sheet.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/tv/tv_layout.dart';
import 'package:lumtub/youtube_notifications.dart';
import 'package:material_ui/material_ui.dart';

class _Source implements BellSource {
  @override
  bool signedIn = true;

  @override
  bool unlocked = true;

  @override
  Future<BellAnswer?> bell(Map<String, Object?> ask, {bool userAsked = false}) async =>
      switch (ask['action']) {
        'unseen' => (status: 200, json: jsonEncode({'unseen': 120})),
        'inbox' => (
            status: 200,
            json: jsonEncode({
              'notices': [
                {
                  'id': '1',
                  'message': 'A channel uploaded: a rather long title that runs over the line',
                  'sent': '2 hours ago',
                  'read': false,
                  'link': 'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
                },
                {'id': '2', 'message': 'Someone replied to your comment', 'read': true},
              ],
              'more': 'next',
            }),
          ),
        _ => (status: 200, json: null),
      };
}

/// The bell and its list in every built-in skin, light and dark: the count
/// and the words stay readable on what they are drawn on, the unread mark
/// stands out, and nothing overflows.
void main() {
  final dirs = Directory('skins')
      .listSync()
      .whereType<Directory>()
      .where((d) => File('${d.path}/skin.jsonc').existsSync() && !d.path.endsWith('template'))
      .toList()
    ..sort((a, b) => a.path.compareTo(b.path));
  final themes = <String, ThemeData>{
    for (final mode in Brightness.values)
      'no skin, ${mode.name}': buildAppTheme(const Color(0xFF3366FF), mode),
    for (final dir in dirs)
      for (final mode in Brightness.values)
        '${dir.path}, ${mode.name}': () {
          final skin = Skin.parse(decodeJsonc(File('${dir.path}/skin.jsonc').readAsStringSync()),
              folder: dir.path, builtIn: true);
          final side = skin.forBrightness(mode);
          return buildAppTheme(const Color(0xFF3366FF), side.brightness, skin: side);
        }(),
  };

  for (final MapEntry(key: name, value: theme) in themes.entries) {
    test('$name: the bell and its list are readable', () {
      final scheme = theme.colorScheme;
      Color solid(Color c, Color under) => Color.alphaBlend(c, under);
      final badge = theme.badgeTheme;
      expect(contrastRatio(badge.textColor!, badge.backgroundColor!), greaterThanOrEqualTo(4.45),
          reason: 'unread count');
      for (final ground in [
        theme.bottomSheetTheme.backgroundColor!,
        theme.dialogTheme.backgroundColor!,
      ]) {
        final bg = solid(ground, scheme.surface);
        expect(contrastRatio(solid(scheme.onSurface, bg), bg), greaterThanOrEqualTo(4.45),
            reason: 'message');
        expect(contrastRatio(solid(scheme.onSurfaceVariant, bg), bg), greaterThanOrEqualTo(4.45),
            reason: 'time');
        expect(contrastRatio(solid(scheme.primary, bg), bg), greaterThanOrEqualTo(3),
            reason: 'unread mark');
      }
    });

    testWidgets('$name: the list lays out at text x2 in a narrow sheet', (tester) async {
      final bell = NotificationBell(_Source());
      await tester.pumpWidget(MaterialApp(
        theme: theme,
        home: MediaQuery(
          data: const MediaQueryData(size: Size(360, 640), textScaler: TextScaler.linear(2)),
          child: Scaffold(
            body: SheetScope(
              child: Column(children: [
                BellBadge(bell: bell, icon: const Icon(Icons.notifications)),
                Expanded(child: NotificationsPanel(bell: bell)),
              ]),
            ),
          ),
        ),
      ));
      await bell.count();
      await tester.pump();
      await tester.pump();
      expect(tester.takeException(), isNull);
      expect(find.text('99+'), findsOneWidget);
      expect(find.textContaining('rather long title'), findsOneWidget);
      expect(find.text('Someone replied to your comment'), findsOneWidget);
      bell.dispose();
    });
  }

  testWidgets('on a TV every row is at least the TV focus size', (tester) async {
    Device.tv = true;
    addTearDown(() => Device.tv = false);
    final bell = NotificationBell(_Source());
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(const Color(0xFF3366FF), Brightness.dark),
      home: Scaffold(body: SheetScope(child: NotificationsPanel(bell: bell))),
    ));
    await tester.pump();
    await tester.pump();
    final rows = find.byType(NoticeRow);
    expect(rows, findsNWidgets(2));
    for (final row in rows.evaluate()) {
      expect(tester.getSize(find.byWidget(row.widget)).height,
          greaterThanOrEqualTo(TvLayout.focusMin));
    }
    bell.dispose();
  });

  testWidgets('picking a notice closes the list with it', (tester) async {
    final bell = NotificationBell(_Source());
    YoutubeNotice? picked;
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(const Color(0xFF3366FF), Brightness.light),
      home: Builder(
        builder: (context) => TextButton(
          onPressed: () async => picked = await showDialog<YoutubeNotice>(
              context: context, builder: (context) => NotificationsPanel(bell: bell)),
          child: const Text('open'),
        ),
      ),
    ));
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Someone replied to your comment'));
    await tester.pumpAndSettle();
    expect(picked?.id, '2');
    expect(find.byType(NotificationsPanel), findsNothing);
    bell.dispose();
  });

  test('the bell names its count for a screen reader', () {
    expect(bellName(0), 'Notifications');
    expect(bellName(3), 'Notifications, 3 new');
    expect(bellCount(150), '99+');
  });
}
