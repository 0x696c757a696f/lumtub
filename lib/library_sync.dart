import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter/foundation.dart';

import 'app_directories.dart' show writeFileAtomic;
import 'app_log.dart';
import 'library_store.dart';
import 'models.dart' show VideoItem;

/// A document a sync folder keeps for a store that only has plain values:
/// the merged document taken in last ([base]), so the next sync can tell
/// what was added, removed or changed here since (shared_sync.rs).
class StampBase {
  StampBase(this.file);

  final File file;
  Object? _doc;
  String? _text;
  Future<void>? _loading;

  Object? get doc => _doc;

  Future<void> load() => _loading ??= () async {
        try {
          if (!await file.exists()) return;
          final text = await file.readAsString();
          _doc = await Isolate.run(() => jsonDecode(text));
          _text = text;
        } catch (e) {
          logWarn('Could not read ${file.path}: $e');
        }
      }();

  /// Keeps [doc] as the base, written only when it differs.
  Future<void> keep(Object? doc) async {
    final text = jsonEncode(doc);
    _doc = doc;
    if (text == _text) return;
    _text = text;
    try {
      await writeFileAtomic(file, text);
    } catch (e) {
      logWarn('Could not save ${file.path}: $e');
    }
  }

  Future<void> forget() async {
    _doc = null;
    _text = null;
    try {
      await file.delete();
    } catch (_) {}
  }

  /// The document a sync sends for [current], what this device has now.
  Map<String, Object?> stamped(Object? current) =>
      {'base': _doc, 'current': current, 'now': DateTime.now().millisecondsSinceEpoch};
}

/// Followed channels and their groups, favorites, 稍后观看 and the user's
/// own playlists in a sync folder. Copies of the YouTube account's
/// playlists, watch progress and live marks stay on this device.
class LibrarySync extends ChangeNotifier {
  LibrarySync(this.library, this.store, File baseFile) : base = StampBase(baseFile) {
    library.addListener(_libraryChanged);
    _signature = _sign();
  }

  /// Tells when the library changed; [store] holds it.
  final Listenable library;
  final LibraryStore store;
  final StampBase base;

  int _revision = 0;
  int _signature = 0;

  /// Moves when the synced part of the library changes, not when its feed
  /// or pictures load.
  int get revision => _revision;

  int _sign() {
    final s = store;
    return Object.hashAll([
      for (final c in s.channels) c.id,
      0,
      for (final v in s.favorites) v.id,
      0,
      for (final v in s.watchLater) v.id,
      0,
      for (final p in s.playlists)
        if (!p.id.startsWith(remotePlaylistPrefix)) Object.hash(p.id, p.name, p.items.length),
      0,
      for (final g in s.channelGroups) Object.hash(g.name, Object.hashAllUnordered(g.channels)),
    ]);
  }

  void _libraryChanged() {
    final next = _sign();
    if (next == _signature) return;
    _signature = next;
    _revision++;
    notifyListeners();
  }

  Object? snapshot() => base.stamped(store.backup().toJson());

  /// Takes in [doc], the library merged with the other devices'.
  /// [apply] puts a changed library in place and saves it.
  Future<void> absorb(Object? doc, void Function(LibraryBackup) apply) async {
    await base.keep(doc);
    final synced = await Isolate.run(() => LibraryBackup.parse(libraryOf(doc)));
    if (!sameLibrary(store.backup(), synced)) {
      apply(synced);
      _signature = _sign();
    }
  }

  @override
  void dispose() {
    library.removeListener(_libraryChanged);
    super.dispose();
  }
}

int _at(Object? entry) => entry is Map && entry['at'] is int ? entry['at'] as int : 0;

/// The live entries of a merged set, oldest first.
List<(String, Map<Object?, Object?>)> _alive(Object? set) {
  final items = set is Map ? set['items'] : null;
  if (items is! Map) return const [];
  final rows = [
    for (final MapEntry(:key, :value) in items.entries)
      if (key is String && value is Map) (key, value)
  ];
  rows.sort((a, b) {
    final t = _at(a.$2).compareTo(_at(b.$2));
    return t != 0 ? t : a.$1.compareTo(b.$1);
  });
  return rows;
}

/// A merged library document (shared_sync.rs) as the `library` part of a
/// backup: favorites and 稍后观看 newest first, the rest in the order
/// they were added.
Map<String, Object?> libraryOf(Object? doc) {
  if (doc is! Map) return const {};
  List<Object?> values(Object? set, {bool newestFirst = false}) {
    final rows = [for (final (_, e) in _alive(set)) e['v']];
    return newestFirst ? rows.reversed.toList() : rows;
  }

  return {
    'channels': values(doc['channels']),
    'favorites': values(doc['favorites'], newestFirst: true),
    'watchLater': values(doc['watchLater'], newestFirst: true),
    'playlists': [
      for (final (id, p) in _alive(doc['playlists']))
        {'id': id, 'name': p['name'] ?? '', 'items': values(p['items'])}
    ],
    'groups': [
      for (final (name, g) in _alive(doc['groups'])) {'name': name, 'channels': g['v'] ?? const []}
    ],
  };
}

/// Whether [a] and [b] hold the same entries in the same order.
bool sameLibrary(LibraryBackup a, LibraryBackup b) {
  bool same<T>(List<T> x, List<T> y, String Function(T) id) {
    if (x.length != y.length) return false;
    for (var i = 0; i < x.length; i++) {
      if (id(x[i]) != id(y[i])) return false;
    }
    return true;
  }

  String video(VideoItem v) => v.id;
  return same(a.channels, b.channels, (c) => c.id) &&
      same(a.favorites, b.favorites, video) &&
      same(a.watchLater, b.watchLater, video) &&
      same(a.playlists, b.playlists,
          (p) => '${p.id}\n${p.name}\n${[for (final v in p.items) v.id].join(',')}') &&
      same(a.groups, b.groups, (g) => '${g.$1}\n${(g.$2.toList()..sort()).join(',')}');
}
