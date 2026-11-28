import 'dart:convert';

import 'package:flutter/services.dart';

import '../app_log.dart';

/// A channel made for learners of [language], or spoken clearly for
/// natives, whose uploads graded listening mixes in for a learner at
/// [tier] (0 beginner, 1 intermediate, 2 advanced). Listed in
/// assets/learning/seed_channels.json; the "Seed channels" workflow
/// (.github/learning/seed_channels.py) checks each month that it still
/// opens, still uploads and has written subtitles in the language, and
/// fills in its channel [id].
class SeedChannel {
  const SeedChannel(this.language, this.tier, this.handle, {this.id, this.status = 'unchecked'});

  final String language;
  final int tier;

  /// The YouTube handle, without the @.
  final String handle;

  /// The channel id, once checked.
  final String? id;

  /// unchecked, ok, inactive (nothing new for half a year), fewSubtitles
  /// (too few written subtitles in [language]) or missing (the handle
  /// does not open).
  final String status;

  /// Whether to read it: anything the check did not turn down.
  bool get usable => status == 'unchecked' || status == 'ok';

  static final _handle = RegExp(r'^[A-Za-z0-9._-]{3,30}$');
  static final _id = RegExp(r'^UC[\w-]{22}$');

  static SeedChannel? fromJson(Object? json) {
    if (json is! Map) return null;
    final language = json['language'], tier = json['tier'], handle = json['handle'];
    if (language is! String || tier is! int || tier < 0 || tier > 2) return null;
    if (handle is! String || !_handle.hasMatch(handle)) return null;
    final id = json['id'];
    final status = json['status'];
    return SeedChannel(language, tier, handle,
        id: id is String && _id.hasMatch(id) ? id : null,
        status: status is String ? status : 'unchecked');
  }

  /// The channels in [source], the file's text; broken entries are left
  /// out.
  static List<SeedChannel> parse(String source) {
    final json = jsonDecode(source);
    final list = json is Map ? json['channels'] : null;
    if (list is! List) return const [];
    return list.map(SeedChannel.fromJson).whereType<SeedChannel>().toList();
  }
}

Future<List<SeedChannel>>? _all;

/// The usable seed channels for a learner of [language] at [tier], none
/// twice; none when the file cannot be read.
Future<List<SeedChannel>> seedChannelsOf(String language, int tier) async {
  final all = await (_all ??= rootBundle
      .loadString('assets/learning/seed_channels.json')
      .then(SeedChannel.parse)
      .catchError((Object e) {
    logWarn('Could not read the seed channels: $e');
    return const <SeedChannel>[];
  }));
  final seen = <String>{};
  final t = tier.clamp(0, 2);
  return [
    for (final c in all)
      if (c.language == language && c.tier == t && c.usable && seen.add(c.handle.toLowerCase())) c
  ];
}
