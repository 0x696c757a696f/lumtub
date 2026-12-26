import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:lumtub/channel_sort.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';
import 'package:lumtub/video_repository.dart';
import 'package:lumtub/youtube_listing.dart';

Map<String, Object> _video(String id) => {
      'videoRenderer': {
        'videoId': id,
        'title': {
          'runs': [
            {'text': 'Video $id'}
          ]
        },
        'ownerText': {
          'runs': [
            {'text': 'Chan'}
          ]
        },
        'shortBylineText': {
          'runs': [
            {
              'text': 'Chan',
              'navigationEndpoint': {
                'browseEndpoint': {'browseId': 'UCxxxxxxxxxxxxxxxxxxxxxx'}
              }
            }
          ]
        },
        'lengthText': {'simpleText': '1:05'},
        'viewCountText': {'simpleText': '1,234 views'},
      },
    };

Map<String, Object> _tab(List<Object> sections) => {
      'contents': {
        'twoColumnBrowseResultsRenderer': {
          'tabs': [
            {
              'tabRenderer': {
                'selected': true,
                'content': {
                  'sectionListRenderer': {'contents': sections}
                },
              },
            },
          ],
        },
      },
    };

Map<String, Object> _playlist(String id) => {
      'lockupViewModel': {'contentId': id, 'contentType': 'LOCKUP_CONTENT_TYPE_PLAYLIST'}
    };

void main() {
  final skip = NativeCore.instance == null ? 'needs lumtub_core (LUMTUB_CORE_DLL)' : null;

  test('searches page by page through the web API', () async {
    final bodies = <Map<dynamic, dynamic>>[];
    final client = MockClient((request) async {
      final body = jsonDecode(request.body) as Map;
      bodies.add(body);
      expect(request.url.path, '/youtubei/v1/search');
      if (body['continuation'] == null) {
        return http.Response(
            jsonEncode({
              'contents': {
                'twoColumnSearchResultsRenderer': {
                  'primaryContents': {
                    'sectionListRenderer': {
                      'contents': [
                        {
                          'itemSectionRenderer': {
                            'contents': [_video('aaaaaaaaaaa'), _video('bbbbbbbbbbb')]
                          }
                        },
                        {
                          'continuationItemRenderer': {
                            'continuationEndpoint': {
                              'continuationCommand': {'token': 'NEXT'}
                            }
                          }
                        },
                      ]
                    }
                  }
                }
              },
            }),
            200);
      }
      return http.Response(
          jsonEncode({
            'onResponseReceivedCommands': [
              {
                'appendContinuationItemsAction': {
                  'continuationItems': [
                    {
                      'itemSectionRenderer': {
                        'contents': [_video('bbbbbbbbbbb'), _video('ccccccccccc')]
                      }
                    },
                  ]
                }
              }
            ],
          }),
          200);
    });
    final repository = VideoRepository('/no/yt-dlp', client: client);
    final listing = repository.search(' cats ', filter: SearchFilter.videos, region: 'jp');
    final items = (await listing.next(10).toList()).cast<VideoItem>();
    expect(items.map((v) => v.id), ['aaaaaaaaaaa', 'bbbbbbbbbbb', 'ccccccccccc']);
    expect((
      items.first.title,
      items.first.channel,
      items.first.channelId,
      items.first.duration,
      items.first.viewCount
    ), (
      'Video aaaaaaaaaaa',
      'Chan',
      'UCxxxxxxxxxxxxxxxxxxxxxx',
      65,
      1234
    ));
    expect(bodies.first['query'], 'cats');
    expect(bodies.first['params'], 'EgIQAQ%3D%3D');
    expect((bodies.first['context'] as Map)['client'], containsPair('gl', 'JP'));
    expect((bodies.first['context'] as Map)['client'], containsPair('hl', 'en'));
    expect(bodies.last['continuation'], 'NEXT');
    expect(listing.done, isTrue);
    // Asked in the language looked for, every page.
    bodies.clear();
    await repository.search('gatti', region: 'it', hl: 'it').next(10).toList();
    expect([for (final b in bodies) ((b['context'] as Map)['client'] as Map)['hl']], ['it', 'it']);
  }, skip: skip);

  test('a page with no new videos does not end a search that goes on', () async {
    var pages = 0;
    final client = MockClient((request) async {
      final body = jsonDecode(request.body) as Map;
      pages++;
      final token = body['continuation'] as String?;
      final items = switch (token) {
        null => [_video('aaaaaaaaaaa')],
        'P1' => [_video('aaaaaaaaaaa')],
        _ => [_video('bbbbbbbbbbb')],
      };
      final next = switch (token) { null => 'P1', 'P1' => 'P2', _ => 'P1' };
      return http.Response(
          jsonEncode({
            'onResponseReceivedCommands': [
              {
                'appendContinuationItemsAction': {
                  'continuationItems': [
                    {
                      'itemSectionRenderer': {'contents': items}
                    },
                    {
                      'continuationItemRenderer': {
                        'continuationEndpoint': {
                          'continuationCommand': {'token': next}
                        }
                      }
                    },
                  ]
                }
              }
            ],
          }),
          200);
    });
    final repository = VideoRepository('/no/yt-dlp', client: client);
    final items = (await repository.search('cats', filter: SearchFilter.videos).next(10).toList())
        .cast<VideoItem>();
    expect(items.map((v) => v.id), ['aaaaaaaaaaa', 'bbbbbbbbbbb']);
    expect(pages, 3, reason: 'a token seen before ends it');
  }, skip: skip);

  test('reads a channel tab with its params', () async {
    String? params;
    final client = MockClient((request) async {
      params = (jsonDecode(request.body) as Map)['params'] as String?;
      return http.Response(
          jsonEncode({
            'contents': {
              'twoColumnBrowseResultsRenderer': {
                'tabs': [
                  {
                    'tabRenderer': {
                      'selected': true,
                      'content': {
                        'richGridRenderer': {
                          'contents': [
                            {
                              'richItemRenderer': {'content': _video('ddddddddddd')}
                            },
                          ]
                        }
                      }
                    }
                  },
                ]
              }
            },
          }),
          200);
    });
    const channel = ChannelRef('UCxxxxxxxxxxxxxxxxxxxxxx', 'Chan');
    final items = await VideoRepository('/no/yt-dlp', client: client)
        .channelTab(channel, ChannelTab.shorts)
        .next(5)
        .toList();
    expect(items.cast<VideoItem>().single.id, 'ddddddddddd');
    expect(params, 'EgZzaG9ydHPyBgUKA5oBAA%3D%3D');
  }, skip: skip);

  test('upcoming live streams are the shelf of the Live page, for the country', () async {
    Map<String, dynamic>? asked;
    String? path;
    final client = MockClient((request) async {
      asked = jsonDecode(request.body) as Map<String, dynamic>;
      path = request.url.path;
      final upcoming = _video('uuuuuuuuuuu');
      (upcoming['videoRenderer']! as Map<String, Object>)['upcomingEventData'] = {
        'startTime': '1798387200'
      };
      return http.Response(
          jsonEncode({
            'contents': {
              'twoColumnBrowseResultsRenderer': {
                'tabs': [
                  {
                    'tabRenderer': {
                      'selected': true,
                      'content': {
                        'richGridRenderer': {
                          'contents': [
                            {
                              'richItemRenderer': {'content': upcoming}
                            },
                          ]
                        }
                      }
                    }
                  },
                ]
              }
            },
          }),
          200);
    });
    final items = await VideoRepository('/no/yt-dlp', client: client)
        .upcomingLive(region: 'it', hl: 'it')
        .next(5)
        .toList();
    final item = items.cast<VideoItem>().single;
    expect(item.id, 'uuuuuuuuuuu');
    expect(item.isUpcoming, isTrue);
    expect(item.scheduledStart?.millisecondsSinceEpoch, 1798387200000);
    expect(path, '/youtubei/v1/browse');
    expect(asked!['browseId'], 'UC4R8DWoMoI7CAwX8_LjQHig');
    expect(asked!['params'], 'EgdsaXZldGFikgEDCKMK');
    final context = (asked!['context'] as Map)['client'] as Map;
    expect(context['gl'], 'IT');
    expect(context['hl'], 'it');
  }, skip: skip);

  test('a playlists tab made of rows lists each whole row after the rows', () async {
    final asked = <Map<String, dynamic>>[];
    final client = MockClient((request) async {
      final body = jsonDecode(request.body) as Map<String, dynamic>;
      asked.add(body);
      final answer = body['params'] == 'ROW'
          ? _tab([
              {
                'itemSectionRenderer': {
                  'contents': [
                    {
                      'gridRenderer': {
                        'items': [
                          _playlist('PLrowrowrow1'),
                          _playlist('PLrowrowrow2'),
                          _playlist('PLrowrowrow3')
                        ]
                      }
                    },
                  ],
                },
              },
            ])
          : _tab([
              {
                'itemSectionRenderer': {
                  'contents': [
                    {
                      'shelfRenderer': {
                        'endpoint': {
                          'browseEndpoint': {
                            'browseId': 'UCaaaaaaaaaaaaaaaaaaaaaa',
                            'params': 'ROW'
                          }
                        },
                        'content': {
                          'horizontalListRenderer': {
                            'items': [_playlist('PLrowrowrow1')]
                          }
                        },
                      },
                    },
                  ],
                },
              },
            ]);
      return http.Response(jsonEncode(answer), 200);
    });
    final lines = await YoutubeListing(client)
        .channelTab('UCaaaaaaaaaaaaaaaaaaaaaa', ChannelTab.playlists)
        .toList();
    final ids = [for (final line in lines) (jsonDecode(line) as Map)['id']];
    expect(ids, ['PLrowrowrow1', 'PLrowrowrow2', 'PLrowrowrow3']);
    expect([for (final b in asked) b['params']], ['EglwbGF5bGlzdHPyBgQKAkIA', 'ROW']);
  }, skip: skip);

  test('a tab the channel lacks lists nothing and says which tabs it has', () async {
    Map<String, Object> tab(String path, String title, {bool selected = false}) => {
          'tabRenderer': {
            'title': title,
            'selected': selected,
            'endpoint': {
              'commandMetadata': {
                'webCommandMetadata': {'url': '/@chan/$path'}
              },
            },
            if (selected)
              'content': {
                'richGridRenderer': {
                  'contents': [
                    {
                      'richItemRenderer': {'content': _video('eeeeeeeeeee')}
                    },
                  ]
                }
              },
          },
        };
    // Asked for playlists, a channel without any answers with its videos.
    final client = MockClient((request) async => http.Response(
        jsonEncode({
          'contents': {
            'twoColumnBrowseResultsRenderer': {
              'tabs': [
                tab('featured', 'Home'),
                tab('videos', 'Videos', selected: true),
                tab('shorts', 'Shorts'),
                tab('posts', 'Posts'),
              ]
            }
          },
        }),
        200));
    const channel = ChannelRef('UCxxxxxxxxxxxxxxxxxxxxxx', 'Chan');
    final repository = VideoRepository('/no/yt-dlp', client: client);
    final heard = <Set<ChannelTab>>[];
    final missing = await repository
        .channelTab(channel, ChannelTab.playlists, onTabs: heard.add)
        .next(5)
        .toList();
    expect(missing, isEmpty);
    expect(heard, [
      {ChannelTab.videos, ChannelTab.shorts, ChannelTab.posts}
    ]);
    final videos =
        await repository.channelTab(channel, ChannelTab.videos, onTabs: heard.add).next(5).toList();
    expect(videos.cast<VideoItem>().single.id, 'eeeeeeeeeee');
    expect(heard, hasLength(2));
  }, skip: skip);

  test('an order follows its sort chip or menu; one the tab lacks ends in MissingChannelSort',
      () async {
    final asked = <Map<String, dynamic>>[];
    Map<String, Object> chip(String name, String token) => {
          'listItemViewModel': {
            'title': {'content': name},
            'rendererContext': {
              'commandContext': {
                'onTap': {
                  'innertubeCommand': {
                    'continuationCommand': {'token': token}
                  }
                }
              }
            }
          }
        };
    Map<String, Object> tab(Map<String, Object> content) => {
          'contents': {
            'twoColumnBrowseResultsRenderer': {
              'tabs': [
                {
                  'tabRenderer': {'selected': true, 'content': content}
                },
              ],
            },
          },
        };
    // Videos as a channel with members-only videos lists them: the orders
    // are in a drop-down.
    final videos = tab({
      'richGridRenderer': {
        'contents': [
          {
            'richItemRenderer': {'content': _video('latestvid01')}
          },
        ],
        'header': {
          'chipBarViewModel': {
            'chips': [
              {
                'chipViewModel': {
                  'text': 'Latest',
                  'tapCommand': {
                    'innertubeCommand': {
                      'showSheetCommand': {
                        'panelLoadingStrategy': {
                          'inlineContent': {
                            'sheetViewModel': {
                              'content': {
                                'listViewModel': {
                                  'listItems': [chip('Latest', 'L'), chip('Popular', 'P')]
                                }
                              }
                            }
                          }
                        }
                      }
                    }
                  }
                }
              },
            ]
          }
        },
      }
    });
    final playlists = tab({
      'sectionListRenderer': {
        'contents': <Object>[],
        'subMenu': {
          'channelSubMenuRenderer': {
            'sortSetting': {
              'sortFilterSubMenuRenderer': {
                'subMenuItems': [
                  {
                    'title': 'Last video added',
                    'navigationEndpoint': {
                      'browseEndpoint': {'browseId': 'UCxxxxxxxxxxxxxxxxxxxxxx', 'params': 'LAD'}
                    }
                  },
                ]
              }
            }
          }
        },
      }
    });
    final client = MockClient((request) async {
      final body = jsonDecode(request.body) as Map<String, dynamic>;
      asked.add(body);
      final Object answer = switch (body) {
        {'continuation': 'P'} => {
            'onResponseReceivedActions': [
              {
                'appendContinuationItemsAction': {
                  'continuationItems': [
                    {
                      'richItemRenderer': {'content': _video('popularvd01')}
                    },
                  ]
                }
              }
            ]
          },
        {'params': 'LAD'} => _tab([
            {
              'itemSectionRenderer': {
                'contents': [
                  {
                    'gridRenderer': {
                      'items': [_playlist('PLlastadded01')]
                    }
                  }
                ]
              }
            }
          ]),
        {'params': 'EglwbGF5bGlzdHPyBgQKAkIA'} => playlists,
        _ => videos,
      };
      return http.Response(jsonEncode(answer), 200);
    });
    const channel = ChannelRef('UCxxxxxxxxxxxxxxxxxxxxxx', 'Chan');
    final repository = VideoRepository('/no/yt-dlp', client: client);
    final popular = await repository
        .channelTab(channel, ChannelTab.videos, sort: ChannelSort.popular)
        .next(5)
        .toList();
    expect(popular.cast<VideoItem>().map((v) => v.id), ['popularvd01']);
    expect(asked.last, containsPair('continuation', 'P'));

    final byNewestVideo = await repository
        .channelTab(channel, ChannelTab.playlists, sort: ChannelSort.lastVideoAdded)
        .next(5)
        .toList();
    expect(byNewestVideo.cast<PlaylistResult>().single.id, 'PLlastadded01');
    expect(asked.last, containsPair('params', 'LAD'));

    // No Oldest in the drop-down: neither the default order nor yt-dlp's
    // is shown under its name.
    asked.clear();
    await expectLater(
        repository.channelTab(channel, ChannelTab.videos, sort: ChannelSort.oldest).next(5),
        emitsError(isA<MissingChannelSort>()));
    expect(asked, hasLength(1));
    final instead = await repository
        .channelTab(channel, ChannelTab.videos, sort: ChannelSort.oldest)
        .onFailure<MissingChannelSort>(() => repository.channelTab(channel, ChannelTab.videos))
        .next(5)
        .toList();
    expect(instead.cast<VideoItem>().single.id, 'latestvid01');
  }, skip: skip);

  test('reads a releases tab: albums and singles as playlists', () async {
    String? params;
    final client = MockClient((request) async {
      params = (jsonDecode(request.body) as Map)['params'] as String?;
      return http.Response(
          jsonEncode({
            'contents': {
              'twoColumnBrowseResultsRenderer': {
                'tabs': [
                  {
                    'tabRenderer': {
                      'title': 'Releases',
                      'selected': true,
                      'endpoint': {
                        'commandMetadata': {
                          'webCommandMetadata': {'url': '/@band/releases'}
                        }
                      },
                      'content': {
                        'richGridRenderer': {
                          'contents': [
                            {
                              'richItemRenderer': {
                                'content': {
                                  'playlistRenderer': {
                                    'playlistId': 'OLAK5uy_album0000000000000000000000000001',
                                    'title': {'simpleText': 'First album'},
                                    'videoCount': '12',
                                  }
                                }
                              }
                            },
                          ]
                        }
                      }
                    }
                  },
                ]
              }
            },
          }),
          200);
    });
    const channel = ChannelRef('UCxxxxxxxxxxxxxxxxxxxxxx', 'Chan');
    final items = await VideoRepository('/no/yt-dlp', client: client)
        .channelTab(channel, ChannelTab.releases)
        .next(5)
        .toList();
    final album = items.cast<PlaylistResult>().single;
    expect((album.id, album.title, album.count),
        ('OLAK5uy_album0000000000000000000000000001', 'First album', 12));
    expect(params, 'EghyZWxlYXNlc_IGBQoDsgEA');
  }, skip: skip);

  test('an order is not lost when yt-dlp lists the tab, and a missing one is passed on', () async {
    final repository =
        VideoRepository('/no/yt-dlp', client: MockClient((_) async => http.Response('', 500)));
    const channel = ChannelRef('UCxxxxxxxxxxxxxxxxxxxxxx', 'Chan');
    // Podcasts are always listed by yt-dlp, which cannot order a tab.
    await expectLater(
        repository.channelTab(channel, ChannelTab.podcasts, sort: ChannelSort.popular).next(5),
        emitsError(isA<MissingChannelSort>()));
    // The web API failing does not leave the order to yt-dlp either.
    await expectLater(
        repository.channelTab(channel, ChannelTab.videos, sort: ChannelSort.popular).next(5),
        emitsError(isA<MissingChannelSort>()));
    await expectLater(
        YoutubeListing.orElse(() => Stream.error(const MissingChannelSort('Popular')),
            () => Stream.value('fallback')),
        emitsError(isA<MissingChannelSort>()));
  }, skip: skip);

  test('a missing tab does not ask yt-dlp', () async {
    var asked = false;
    Stream<String> fallback() {
      asked = true;
      return Stream.value('fallback');
    }

    expect(
        await YoutubeListing.orElse(
                () => Stream.error(const MissingChannelTab(ChannelTab.podcasts)), fallback)
            .toList(),
        isEmpty);
    expect(asked, isFalse);
  });

  test('falls back when the web API fails or finds nothing, not after it listed something',
      () async {
    Stream<String> fallback() => Stream.fromIterable(['fallback']);
    expect(
        await YoutubeListing.orElse(() => Stream.error(StateError('HTTP 500')), fallback).toList(),
        ['fallback']);
    expect(
        await YoutubeListing.orElse(() => const Stream.empty(), fallback).toList(), ['fallback']);
    Stream<String> partial() async* {
      yield 'web';
      throw StateError('later');
    }

    await expectLater(
        YoutubeListing.orElse(partial, fallback), emitsInOrder(['web', emitsError(isStateError)]));
  });

  test("with no yt-dlp to start, YouTube's own failure is the one reported", () async {
    const offline = SocketException('Network is unreachable');
    Stream<String> noYtDlp() => Stream.error(const ProcessException('', [], 'No such file'));
    await expectLater(YoutubeListing.orElse(() => Stream.error(offline), noYtDlp),
        emitsError(isA<SocketException>()));
    // Nothing failed before: yt-dlp's own error stays.
    await expectLater(YoutubeListing.orElse(() => const Stream.empty(), noYtDlp),
        emitsError(isA<ProcessException>()));
  });

  test('a channel without a tab lists nothing instead of failing', () {
    expect(
        VideoRepository.missingTab(
            'ERROR: [youtube:tab] UCOKz4SMjsjrJ3FHuVVj_sng: This channel does not have a videos tab'),
        isTrue);
    expect(
        VideoRepository.missingTab(
            'ERROR: [youtube:tab] UC1: This channel does not have a shorts tab'),
        isTrue);
    expect(VideoRepository.missingTab('ERROR: [youtube] abc: Video unavailable'), isFalse);
  });

  test('a search that finds only channels still asks yt-dlp', () async {
    Stream<String> fallback() => Stream.value('fallback');
    const channel = '{"_type":"url","ie_key":"YoutubeTab","url":"https://www.youtube.com/@a"}';
    const video = '{"_type":"url","ie_key":"Youtube","url":"https://www.youtube.com/watch?v=a"}';
    expect(
        await YoutubeListing.orElse(() => Stream.value(channel), fallback, videos: true).toList(),
        [channel, 'fallback']);
    expect(
        await YoutubeListing.orElse(() => Stream.fromIterable([channel, video]), fallback,
                videos: true)
            .toList(),
        [channel, video]);
    expect(await YoutubeListing.orElse(() => Stream.value(channel), fallback).toList(), [channel]);
  });
}
