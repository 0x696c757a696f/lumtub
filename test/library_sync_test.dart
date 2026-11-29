import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/library_store.dart';
import 'package:lumtub/library_sync.dart';
import 'package:lumtub/models.dart';
import 'package:lumtub/native_core.dart';

/// One device's library, and its side of the sync.
class _Device {
  _Device(Directory folder)
      : store = LibraryStore(File('${folder.path}/library.json')),
        notifier = ChangeNotifier() {
    sync = LibrarySync(notifier, store, File('${folder.path}/learning-sync-library.json'));
  }

  final LibraryStore store;
  final ChangeNotifier notifier;
  late final LibrarySync sync;

  void changed() =>
      // ignore: invalid_use_of_protected_member, invalid_use_of_visible_for_testing_member
      notifier.notifyListeners();

  /// One sync against [folder], the document the folder holds; answers
  /// the document it holds afterwards.
  Future<Object?> syncWith(Object? folder) async {
    final merged = NativeCore.learningMerge('library', sync.snapshot(), folder)!;
    await sync.absorb(merged.doc, (synced) {
      store.replaceSynced(synced);
      changed();
    });
    return merged.doc;
  }

  List<String> get favorites => [for (final v in store.favorites) _short(v)];
}

/// A video whose id is [c] eleven times; shown by [c] alone.
VideoItem _video(String c) =>
    VideoItem(id: c * 11, title: 'Video $c', channel: 'Channel', url: 'https://youtu.be/${c * 11}');

String _short(VideoItem v) => v.id[0];

void main() {
  final core = NativeCore.instance != null;

  test('subscriptions, favorites and playlists follow changes on either device', () async {
    final root = await Directory.systemTemp.createTemp('lumtub-library-sync');
    addTearDown(() => root.delete(recursive: true));
    final pc = _Device(await Directory('${root.path}/pc').create());
    final phone = _Device(await Directory('${root.path}/phone').create());

    pc.store.favorites.addAll([_video('b'), _video('a')]);
    pc.store.channels.add(const ChannelRef('UC1111111111111111111111', 'One'));
    pc.store.createPlaylist('Music').items.add(_video('m'));
    pc.store.playlists.add(LocalPlaylist(id: 'yt:PL1', name: 'From YouTube'));
    pc.changed();
    phone.store.favorites.add(_video('c'));
    phone.changed();

    var folder = await pc.syncWith(null);
    folder = await phone.syncWith(folder);
    expect(phone.favorites.toSet(), {'a', 'b', 'c'});
    expect(phone.store.channels.map((c) => c.id[2]), ['1']);
    expect(phone.store.playlists.map((p) => p.name), ['Music'],
        reason: "the account's own playlists stay on their device");

    // The phone takes "a" out and follows another channel; the PC adds
    // "d" to its playlist.
    phone.store.favorites.removeWhere((v) => _short(v) == 'a');
    phone.store.channels.add(const ChannelRef('UC2222222222222222222222', 'Two'));
    phone.changed();
    pc.store.playlists.first.items.add(_video('d'));
    pc.changed();
    folder = await phone.syncWith(folder);
    folder = await pc.syncWith(folder);
    folder = await phone.syncWith(folder);

    expect(pc.favorites.toSet(), {'b', 'c'});
    expect(pc.store.channels.map((c) => c.id[2]), ['1', '2']);
    expect(pc.store.playlists.map((p) => p.id), contains('yt:PL1'));
    expect([for (final v in phone.store.playlists.first.items) _short(v)], ['m', 'd']);

    // Nothing new on either side: the folder stays as it is.
    expect(await pc.syncWith(folder), folder);
    expect(await phone.syncWith(folder), folder);
  }, skip: core ? false : 'needs the Lumtub core (LUMTUB_CORE_DLL)');

  test('a merged document reads back in the order the app shows', () {
    final doc = {
      'favorites': {
        'items': {
          'o': {'at': 1, 'v': _video('o').toJson()},
          'n': {'at': 2, 'v': _video('n').toJson()},
        },
        'removed': <String, Object?>{},
      },
      'playlists': {
        'items': {
          'p': {
            'at': 1,
            'name': 'Mix',
            'named': 1,
            'items': {
              'items': {
                'y': {'at': 5, 'v': _video('y').toJson()},
                'x': {'at': 4, 'v': _video('x').toJson()},
              }
            }
          }
        }
      },
    };
    final library = LibraryBackup.parse(libraryOf(doc));
    expect(library.favorites.map(_short), ['n', 'o']);
    expect(library.playlists.single.items.map(_short), ['x', 'y']);
  });
}
