import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/app/app_controller.dart';
import 'package:lumtub/app/library_controller.dart';
import 'package:lumtub/channel_sort.dart';
import 'package:lumtub/library_store.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/ui/pages/channel_page.dart';
import 'package:lumtub/ui/theme.dart';
import 'package:lumtub/ui/video_card.dart';
import 'package:lumtub/video_repository.dart';
import 'package:material_ui/material_ui.dart';

/// Params of each tab as Lumtub asks for it.
const _params = {
  'EgZ2aWRlb3PyBgQKAjoA': 'videos',
  'EgZzaG9ydHPyBgUKA5oBAA%3D%3D': 'shorts',
  'EgdzdHJlYW1z8gYECgJ6AA%3D%3D': 'streams',
  'EglwbGF5bGlzdHPyBgQKAkIA': 'playlists',
  'EghyZWxlYXNlc_IGBQoDsgEA': 'releases',
};

/// YouTube's answer for a channel with only Shorts and posts, asked for
/// [path]: a tab it lacks comes back as Home.
Map<String, Object> _answer(String path) {
  final shown = path == 'shorts' ? 'shorts' : 'featured';
  Map<String, Object> tab(String name, String title) => {
        'tabRenderer': {
          'title': title,
          'selected': name == shown,
          'endpoint': {
            'commandMetadata': {
              'webCommandMetadata': {'url': '/@chan/$name'}
            },
          },
          if (name == shown)
            'content': {
              'richGridRenderer': {
                'contents': [
                  {
                    'richItemRenderer': {
                      'content': {
                        'videoRenderer': {
                          'videoId': name == 'shorts' ? 'shortvideo1' : 'homevideo01',
                          'title': {'simpleText': name == 'shorts' ? 'A short' : 'From home'},
                          'lengthText': {'simpleText': '0:30'},
                        }
                      }
                    }
                  },
                ]
              }
            },
        },
      };
  return {
    'contents': {
      'twoColumnBrowseResultsRenderer': {
        'tabs': [
          tab('featured', 'Home'),
          tab('shorts', 'Shorts'),
          tab('posts', 'Posts'),
        ]
      }
    },
  };
}

/// An artist's own music channel: only Home, with an "Albums & Singles"
/// row whose panel lists every release.
Map<String, Object> _artist(String path) {
  Map<String, Object> album(String id, String title) => {
        'lockupViewModel': {
          'contentId': id,
          'contentType': 'LOCKUP_CONTENT_TYPE_ALBUM',
          'metadata': {
            'lockupMetadataViewModel': {
              'title': {'content': title}
            }
          },
        }
      };
  return {
    'contents': {
      'twoColumnBrowseResultsRenderer': {
        'tabs': [
          {
            'tabRenderer': {
              'title': 'Home',
              'selected': true,
              'endpoint': {
                'commandMetadata': {
                  'webCommandMetadata': {'url': '/@artist/featured'}
                },
              },
              'content': {
                'sectionListRenderer': {
                  'contents': [
                    {
                      'itemSectionRenderer': {
                        'contents': [
                          {
                            'shelfRenderer': {
                              'title': {
                                'runs': [
                                  {
                                    'text': 'Albums & Singles',
                                    'navigationEndpoint': {
                                      'showEngagementPanelEndpoint': {
                                        'content': [
                                          album('OLAK5uy_first00000000000000000000000000001',
                                              'First album'),
                                          album('OLAK5uy_second0000000000000000000000000002',
                                              'A single'),
                                        ]
                                      }
                                    }
                                  }
                                ]
                              },
                              'content': {
                                'horizontalListRenderer': {
                                  'items': [
                                    album(
                                        'OLAK5uy_first00000000000000000000000000001', 'First album')
                                  ]
                                }
                              },
                            }
                          }
                        ]
                      }
                    }
                  ]
                }
              },
            }
          },
        ]
      }
    },
  };
}

/// A live tab of streams with these views, newest first, without sort
/// chips, as a channel with few streams answers.
Map<String, Object> _liveWithoutChips() => {
      'contents': {
        'twoColumnBrowseResultsRenderer': {
          'tabs': [
            for (final (name, title) in [('videos', 'Videos'), ('streams', 'Live')])
              {
                'tabRenderer': {
                  'title': title,
                  'selected': name == 'streams',
                  'endpoint': {
                    'commandMetadata': {
                      'webCommandMetadata': {'url': '/@chan/$name'}
                    },
                  },
                  if (name == 'streams')
                    'content': {
                      'richGridRenderer': {
                        'contents': [
                          for (final (id, views) in [
                            ('streamnew01', '20 views'),
                            ('streammid01', '5,000 views'),
                            ('streamold01', '300 views'),
                          ])
                            {
                              'richItemRenderer': {
                                'content': {
                                  'videoRenderer': {
                                    'videoId': id,
                                    'title': {'simpleText': id},
                                    'lengthText': {'simpleText': '1:00:00'},
                                    'viewCountText': {'simpleText': views},
                                  }
                                }
                              }
                            },
                        ]
                      }
                    },
                },
              },
          ]
        }
      },
    };

void main() {
  final skip = NativeCore.instance == null ? 'needs lumtub_core (LUMTUB_CORE_DLL)' : null;
  const channel = ChannelRef('UCshortsonlyxxxxxxxxxxx', 'Chan');

  Future<(AppController, LibraryController)> open(
      WidgetTester tester, Map<String, Object> Function(String path) answer,
      {List<String>? asked}) async {
    final client = MockClient((request) async {
      final params = (jsonDecode(request.body) as Map)['params'] as String?;
      final path = _params[params] ?? params ?? '?';
      asked?.add(path);
      return http.Response(jsonEncode(answer(path)), 200);
    });
    final dir = Directory.systemTemp.createTempSync('lumtub_channel_tabs');
    addTearDown(() => dir.deleteSync(recursive: true));
    final library = LibraryController(LibraryStore(File('${dir.path}/library.json')));
    final controller = AppController()
      ..library = library
      ..debugRepository = VideoRepository('/no/yt-dlp', client: client);
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: VideoActions(
              controller: controller,
              child: ListenableBuilder(
                  listenable: controller,
                  builder: (context, _) => ChannelPage(controller: controller)))),
    ));
    return (controller, library);
  }

  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 8; i++) {
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
      await tester.pump();
    }
  }

  testWidgets("an artist's music channel opens on its albums and singles", (tester) async {
    final asked = <String>[];
    final (controller, library) = await open(tester, _artist, asked: asked);
    controller.openChannel(const ChannelRef('UCartistonlyhomexxxxxxxx', 'Artist'));
    await settle(tester);
    expect(asked, ['videos', 'releases']);
    expect(controller.channelTab, ChannelTab.releases);
    expect(controller.channelTabs, {ChannelTab.releases});
    expect(find.widgetWithText(ChoiceChip, 'Releases'), findsOneWidget);
    expect(find.text('First album'), findsOneWidget);
    expect(find.text('A single'), findsOneWidget);
    // Nothing to order albums by.
    expect(find.widgetWithText(ChoiceChip, 'Popular'), findsNothing);
    expect(tester.takeException(), isNull);
    controller.channelVideos?.dispose();
    unawaited(library.flush());
  }, skip: skip != null);

  testWidgets('Popular on a live tab without sort chips is ordered here by views', (tester) async {
    final (controller, library) = await open(tester, (_) => _liveWithoutChips());
    controller.openChannel(const ChannelRef('UCfewstreamsxxxxxxxxxxxx', 'Chan'));
    await settle(tester);
    controller.setChannelTab(ChannelTab.live);
    await settle(tester);
    expect([for (final v in controller.channelVideos!.items) v.id],
        ['streamnew01', 'streammid01', 'streamold01']);
    controller.setChannelSort(ChannelSort.popular);
    await settle(tester);
    expect([for (final v in controller.channelVideos!.items) v.id],
        ['streammid01', 'streamold01', 'streamnew01']);
    controller.setChannelSort(ChannelSort.oldest);
    await settle(tester);
    expect([for (final v in controller.channelVideos!.items) v.id],
        ['streamold01', 'streammid01', 'streamnew01']);
    expect(tester.takeException(), isNull);
    controller.channelVideos?.dispose();
    unawaited(library.flush());
  }, skip: skip != null);

  testWidgets('a channel shows only the tabs it has, and opens on one it has', (tester) async {
    final asked = <String>[];
    final client = MockClient((request) async {
      final params = (jsonDecode(request.body) as Map)['params'] as String?;
      final path = _params[params] ?? '?';
      asked.add(path);
      return http.Response(jsonEncode(_answer(path)), 200);
    });
    final dir = Directory.systemTemp.createTempSync('lumtub_channel_tabs');
    addTearDown(() => dir.deleteSync(recursive: true));
    final library = LibraryController(LibraryStore(File('${dir.path}/library.json')));
    final controller = AppController()
      ..library = library
      ..debugRepository = VideoRepository('/no/yt-dlp', client: client);
    Future<void> settle() async {
      for (var i = 0; i < 5; i++) {
        await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
        await tester.pump();
      }
    }

    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    controller.openChannel(channel);
    await tester.pumpWidget(MaterialApp(
      theme: buildAppTheme(Colors.red, Brightness.light),
      home: Scaffold(
          body: VideoActions(
              controller: controller,
              child: ListenableBuilder(
                  listenable: controller,
                  builder: (context, _) => ChannelPage(controller: controller)))),
    ));
    await settle();

    // Asked for uploads, YouTube said the channel has none: the page moved
    // to Shorts and never showed Home's videos as uploads.
    expect(asked, ['videos', 'shorts']);
    expect(controller.channelTab, ChannelTab.shorts);
    expect(controller.channelTabs, {ChannelTab.shorts, ChannelTab.posts});
    expect(find.text('A short'), findsOneWidget);
    expect(find.text('From home'), findsNothing);
    for (final tab in ChannelTab.values) {
      final shown = tab == ChannelTab.shorts || tab == ChannelTab.posts;
      expect(find.widgetWithText(ChoiceChip, tab.label), shown ? findsOneWidget : findsNothing,
          reason: tab.name);
    }

    // Opened again, it starts on Shorts without asking for uploads.
    asked.clear();
    controller.openChannel(channel);
    await settle();
    expect(asked, ['shorts']);
    expect(controller.channelTab, ChannelTab.shorts);
    expect(tester.takeException(), isNull);
    controller.channelVideos?.dispose();
    // Cancels the delayed save, which the test clock would never run.
    unawaited(library.flush());
  }, skip: skip != null);
}
