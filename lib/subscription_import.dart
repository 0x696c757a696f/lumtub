import 'dart:convert';
import 'dart:isolate';

import 'native_core.dart';

/// The follow list read from an exported file.
class SubscriptionImport {
  const SubscriptionImport(this.channels, {this.skipped = 0, this.format});

  /// Channel id and name, each channel once, in file order.
  final List<(String id, String name)> channels;

  /// Entries that could not be used: another service, a handle with no
  /// channel id, or a damaged row.
  final int skipped;

  /// What the file was taken for, or null when it was none of the formats.
  final SubscriptionFormat? format;
}

enum SubscriptionFormat { newPipe, freeTube, youtubeJson, csv, opml, lumtub }

/// The largest file read as a subscription export; real ones are far smaller.
const maxSubscriptionFileBytes = 20 << 20;

/// [parseSubscriptions] off the UI thread, for files that can be large.
Future<SubscriptionImport> parseSubscriptionsInBackground(List<int> bytes) =>
    Isolate.run(() => parseSubscriptions(bytes));

/// Reads a NewPipe, FreeTube or YouTube JSON export, a Lumtub settings
/// backup, a Google Takeout or FreeTube CSV, or an OPML file, deciding by
/// the content; read by lumtub_core (crates/lumtub-extractor/src/
/// subscription_import.rs). Never throws: unreadable input, or no core,
/// gives an empty list.
SubscriptionImport parseSubscriptions(List<int> bytes) {
  final core = NativeCore.instance;
  final answer = core?.take(core.withBytes(bytes, core.subscriptionImport));
  final read = answer == null ? null : jsonDecode(answer);
  if (read is! Map<String, dynamic>) return const SubscriptionImport([]);
  return SubscriptionImport(
    [
      for (final pair in read['channels'] as List)
        if (pair case [final String id, final String name]) (id, name),
    ],
    skipped: read['skipped'] as int,
    format: SubscriptionFormat.values.where((f) => f.name == read['format']).firstOrNull,
  );
}

/// [channels] (id and name) as a NewPipe subscriptions export, which
/// NewPipe, FreeTube, LibreTube and Lumtub itself can import.
String newPipeSubscriptions(Iterable<(String id, String name)> channels) =>
    const JsonEncoder.withIndent('  ').convert({
      'app_version': '0.27.6',
      'app_version_int': 1004,
      'subscriptions': [
        for (final (id, name) in channels)
          {'service_id': 0, 'url': 'https://www.youtube.com/channel/$id', 'name': name},
      ],
    });
