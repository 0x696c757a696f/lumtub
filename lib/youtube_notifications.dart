import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:flutter/foundation.dart';

import 'app_log.dart';
import 'friendly_error.dart';
import 'l10n/l10n.dart';

/// One of the account's YouTube notifications, as the Rust core reads it
/// (crates/lumtub-extractor/src/notifications.rs).
@immutable
class YoutubeNotice {
  const YoutubeNotice({
    required this.id,
    required this.message,
    this.sent = '',
    this.avatar,
    this.picture,
    this.read = false,
    this.link,
    this.record,
  });

  /// The notice in [json], or null when it has no message.
  static YoutubeNotice? fromJson(Object? json) {
    if (json case {'message': final String message} when message.isNotEmpty) {
      String? text(String key) => switch (json[key]) { final String value => value, _ => null };
      return YoutubeNotice(
        id: text('id') ?? '',
        message: message,
        sent: text('sent') ?? '',
        avatar: text('avatar'),
        picture: text('picture'),
        read: json['read'] == true,
        link: text('link'),
        record: text('record'),
      );
    }
    return null;
  }

  final String id;

  /// What it says, in the language YouTube was asked in.
  final String message;

  /// When it came, as YouTube words it ("2 hours ago").
  final String sent;

  /// The sender's picture and the video's or post's, https addresses.
  final String? avatar;
  final String? picture;

  /// Opened before, here or on YouTube.
  final bool read;

  /// The youtube.com address it opens.
  final String? link;

  /// What tells YouTube it was opened, which marks it read there too.
  final String? record;

  YoutubeNotice asRead() => YoutubeNotice(
      id: id,
      message: message,
      sent: sent,
      avatar: avatar,
      picture: picture,
      read: true,
      link: link,
      record: record);
}

/// The core's answer about the bell: YouTube's status and, for a 2xx
/// answer, the JSON the core made of it.
typedef BellAnswer = ({int status, String? json});

/// Where the bell asks: the browser sign-in (YoutubeWebSignIn).
abstract interface class BellSource {
  bool get signedIn;

  /// Opened without asking the user again (Windows Hello).
  bool get unlocked;

  /// Asks the core: `{"action": "inbox"|"unseen"|"read", ...}`; null when
  /// signed out, when the user closed the system's prompt, or when the core
  /// has no bell. [userAsked] lets the system's prompt come up.
  Future<BellAnswer?> bell(Map<String, Object?> ask, {bool userAsked = false});
}

/// The account's YouTube notifications (the bell): how many are new, and
/// the list once the user opens it. While the browser sign-in is open and
/// the window shows, the count is asked every [every] (PERFORMANCE.md);
/// failures wait longer, up to [longest]. Nothing is asked while the window
/// is hidden, signed out, or before the sign-in was opened, so the count
/// never brings up Windows Hello on its own.
class NotificationBell extends ChangeNotifier {
  NotificationBell(this.source,
      {this.every = const Duration(minutes: 15),
      this.longest = const Duration(hours: 2),
      Random? random,
      Stopwatch Function()? stopwatch})
      : _random = random ?? Random(),
        _stopwatch = stopwatch ?? Stopwatch.new;

  final BellSource source;
  final Duration every;
  final Duration longest;
  final Random _random;

  /// Makes the monotonic clocks the waits are measured with; tests pass a
  /// fake one.
  final Stopwatch Function() _stopwatch;

  /// New notifications since the list was last opened.
  int unseen = 0;

  /// The list, newest first, once [open] read it.
  List<YoutubeNotice> notices = const [];

  /// Reading the first or a later page.
  bool loading = false;

  /// Why the last page could not be read; null when it was.
  String? error;

  /// The first page was read since the list was opened.
  bool loaded = false;

  String? _more;
  bool _visible = true;
  bool _counts = true;
  bool _disposed = false;
  Timer? _next;
  int _failures = 0;
  bool _counting = false;

  /// Since the count was last asked, on a monotonic clock.
  Stopwatch? _since;

  /// Pages read, so a reply for a list opened earlier is dropped.
  int _generation = 0;
  final _recording = <String>{};

  /// Whether the bell shows: the browser sign-in is there.
  bool get available => source.signedIn;

  /// Whether the list has a page after the ones read.
  bool get hasMore => _more != null;

  /// The window shows ([value] true) or is hidden: counting stops while
  /// it is hidden and resumes, if it is due, when it shows.
  set visible(bool value) {
    if (value == _visible) return;
    _visible = value;
    update();
  }

  /// Whether the new ones are counted (the setting): off, the count is
  /// never asked and [unseen] stays 0; the list still opens.
  bool get counts => _counts;
  set counts(bool value) {
    if (value == _counts) return;
    _counts = value;
    update();
  }

  /// Starts or stops counting after the sign-in or the window changed;
  /// signed out, everything read is forgotten.
  void update() {
    if (_disposed) return;
    if (!available) {
      _next?.cancel();
      _next = null;
      _since = null;
      _failures = 0;
      _generation++;
      final had = unseen != 0 || notices.isNotEmpty || loaded || error != null;
      unseen = 0;
      notices = const [];
      _more = null;
      loaded = false;
      error = null;
      if (had) notifyListeners();
      return;
    }
    if (!_counts) {
      _next?.cancel();
      _next = null;
      _since = null;
      _failures = 0;
      if (unseen != 0) {
        unseen = 0;
        notifyListeners();
      }
      return;
    }
    if (!_visible) {
      _next?.cancel();
      _next = null;
      return;
    }
    if (_next != null || _counting) return;
    final since = _since?.elapsed;
    if (since == null || since >= every) {
      unawaited(count());
    } else {
      _schedule(every - since);
    }
  }

  void _schedule(Duration after) {
    _next?.cancel();
    _next = Timer(after, () {
      _next = null;
      unawaited(count());
    });
  }

  /// The wait after a count: [every], doubled for each failure in a row up
  /// to [longest], with a tenth more or less of jitter.
  Duration _wait() {
    final base = _failures == 0
        ? every
        : Duration(
            microseconds:
                min(every.inMicroseconds * (1 << min(_failures, 8)), longest.inMicroseconds));
    final jitter = (base.inMicroseconds * 0.1 * (_random.nextDouble() * 2 - 1)).round();
    return Duration(microseconds: base.inMicroseconds + jitter);
  }

  /// Asks YouTube how many notifications are new; one count at a time.
  Future<void> count() async {
    if (_counting || _disposed || !available || !_visible || !_counts) return;
    if (!source.unlocked) {
      // The sign-in opens when the user does something with it; the count
      // waits for that rather than asking for Windows Hello.
      _since = _stopwatch()..start();
      _schedule(every);
      return;
    }
    _counting = true;
    final generation = _generation;
    try {
      final answer = await source.bell(const {'action': 'unseen'});
      if (_disposed || generation != _generation || !_counts) return;
      final found = switch (answer) {
        (status: final int s, json: final String json) when s >= 200 && s < 300 =>
          switch (jsonDecode(json)) { {'unseen': final int n} => n, _ => null },
        _ => null,
      };
      if (found == null) {
        _failures++;
        if (answer != null) logWarn('Could not count the YouTube notifications: ${answer.status}');
      } else {
        _failures = 0;
        if (found != unseen) {
          unseen = found;
          notifyListeners();
        }
      }
    } catch (e) {
      _failures++;
      logWarn('Could not count the YouTube notifications: $e');
    } finally {
      _counting = false;
      _since = _stopwatch()..start();
      if (!_disposed && available && _visible && _counts) _schedule(_wait());
    }
  }

  /// The user opened the list: reads its first page. YouTube counts the
  /// notifications as seen once the list is read.
  Future<void> open() async {
    if (_disposed || !available) return;
    _generation++;
    _more = null;
    loaded = false;
    await _page(first: true);
  }

  /// Reads the page after the ones shown.
  Future<void> loadMore() async {
    if (loading || _more == null || !loaded) return;
    await _page(first: false);
  }

  Future<void> _page({required bool first}) async {
    final generation = _generation;
    loading = true;
    error = null;
    notifyListeners();
    try {
      final answer =
          await source.bell({'action': 'inbox', if (!first) 'more': _more}, userAsked: first);
      if (_disposed || generation != _generation) return;
      if (answer == null) {
        error = tr('Sign in to YouTube to see your notifications');
        return;
      }
      if (answer.status == 429) {
        error = tr('Too many requests; YouTube is limiting access for now, try again later');
        return;
      }
      final json = answer.json;
      if (answer.status < 200 || answer.status >= 300 || json == null) {
        logWarn('Could not read the YouTube notifications: ${answer.status}');
        error = tr("Couldn't load your notifications. Try again.");
        return;
      }
      final page = jsonDecode(json);
      final found = <YoutubeNotice>[
        if (page case {'notices': final List<Object?> list})
          for (final item in list)
            if (YoutubeNotice.fromJson(item) case final notice?) notice,
      ];
      final known = first ? <String>{} : {for (final n in notices) n.id};
      final before = first ? 0 : notices.length;
      notices = [
        if (!first) ...notices,
        for (final notice in found)
          if (notice.id.isEmpty || known.add(notice.id)) notice,
      ];
      // A later page with nothing new ends the list, so scrolling to its
      // end never asks for the same page over and over.
      final more = switch (page) { {'more': final String token} => token, _ => null };
      _more = !first && notices.length == before ? null : more;
      loaded = true;
      if (first) unseen = 0;
    } catch (e) {
      if (_disposed || generation != _generation) return;
      logWarn('Could not read the YouTube notifications: $e');
      error = friendlyError(e);
    } finally {
      if (!_disposed && generation == _generation) {
        loading = false;
        notifyListeners();
      }
    }
  }

  /// [notice] was opened: it shows as read, and YouTube is told once.
  void opened(YoutubeNotice notice) {
    if (_disposed) return;
    final at = notices.indexOf(notice);
    if (at >= 0 && !notice.read) {
      notices = [...notices]..[at] = notice.asRead();
      notifyListeners();
    }
    final record = notice.record;
    if (notice.read || record == null) return;
    // Bounded: a long session opens a few hundred at most.
    if (_recording.length >= 500) _recording.clear();
    if (!_recording.add(record)) return;
    unawaited(() async {
      try {
        final answer = await source.bell({'action': 'read', 'record': record});
        if (answer != null && (answer.status < 200 || answer.status >= 300)) {
          logWarn('YouTube did not take a notification as read: ${answer.status}');
        }
      } catch (e) {
        logWarn('Could not mark a YouTube notification read: $e');
      }
    }());
  }

  @override
  void dispose() {
    _disposed = true;
    _next?.cancel();
    super.dispose();
  }
}
