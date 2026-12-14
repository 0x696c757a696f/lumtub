import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/youtube_notifications.dart';

/// A browser sign-in that answers the bell from [answer] and keeps what
/// it was asked.
class _Source implements BellSource {
  _Source(this.answer);

  BellAnswer? Function(Map<String, Object?> ask) answer;
  final asked = <Map<String, Object?>>[];
  final userAsked = <bool>[];

  @override
  bool signedIn = true;

  @override
  bool unlocked = true;

  @override
  Future<BellAnswer?> bell(Map<String, Object?> ask, {bool userAsked = false}) async {
    asked.add(ask);
    this.userAsked.add(userAsked);
    return answer(ask);
  }
}

String _page(List<String> ids, {String? more, Set<String> read = const {}}) => jsonEncode({
      'notices': [
        for (final id in ids)
          {
            'id': id,
            'message': 'Channel uploaded: video $id',
            'sent': '1 hour ago',
            'read': read.contains(id),
            'link': 'https://www.youtube.com/watch?v=dQw4w9WgXc$id',
            'record': 'rec$id',
          },
      ],
      'more': more,
    });

BellAnswer _unseen(int n) => (status: 200, json: jsonEncode({'unseen': n}));

void main() {
  test('reads a notice and skips one without a message', () {
    expect(YoutubeNotice.fromJson({'message': ''}), isNull);
    expect(YoutubeNotice.fromJson('text'), isNull);
    final notice = YoutubeNotice.fromJson(
        {'id': '1', 'message': 'Hi', 'read': true, 'link': 7, 'avatar': 'https://a/b'})!;
    expect(notice.message, 'Hi');
    expect(notice.read, isTrue);
    expect(notice.link, isNull);
    expect(notice.avatar, 'https://a/b');
  });

  test('counts now, then every interval while shown', () {
    fakeAsync((async) {
      var n = 2;
      final source = _Source((ask) => _unseen(n));
      final bell = NotificationBell(source, random: Random(1))..update();
      async.flushMicrotasks();
      expect(bell.unseen, 2);
      expect(source.asked, [
        {'action': 'unseen'}
      ]);
      expect(source.userAsked, [false]);
      n = 5;
      async.elapse(const Duration(minutes: 14));
      expect(bell.unseen, 2);
      async.elapse(const Duration(minutes: 3));
      expect(bell.unseen, 5);
      bell.dispose();
    });
  });

  test('the count setting off: nothing is asked and no number shows', () {
    fakeAsync((async) {
      final source = _Source((ask) => _unseen(3));
      final bell = NotificationBell(source,
          random: Random(1), stopwatch: async.getClock(DateTime(2026)).stopwatch)
        ..update();
      async.flushMicrotasks();
      expect(bell.unseen, 3);
      bell.counts = false;
      expect(bell.unseen, 0);
      async.elapse(const Duration(hours: 3));
      expect(source.asked, hasLength(1));
      expect(bell.available, isTrue);
      bell.counts = true;
      async.flushMicrotasks();
      expect(bell.unseen, 3);
      expect(source.asked, hasLength(2));
      bell.dispose();
    });
  });

  test('the count setting turned off while a count is asked: the answer is dropped', () {
    fakeAsync((async) {
      final answer = Completer<BellAnswer?>();
      final source = _DelayedSource(answer.future);
      final bell = NotificationBell(source, random: Random(1))..update();
      async.flushMicrotasks();
      bell.counts = false;
      answer.complete(_unseen(4));
      async.flushMicrotasks();
      expect(bell.unseen, 0);
      async.elapse(const Duration(hours: 1));
      expect(source.calls, 1);
      bell.dispose();
    });
  });

  test('stops while hidden and catches up when shown again', () {
    fakeAsync((async) {
      final source = _Source((ask) => _unseen(1));
      final bell = NotificationBell(source,
          random: Random(1), stopwatch: async.getClock(DateTime(2026)).stopwatch)
        ..update();
      async.flushMicrotasks();
      expect(source.asked, hasLength(1));
      bell.visible = false;
      async.elapse(const Duration(hours: 3));
      expect(source.asked, hasLength(1));
      bell.visible = true;
      async.flushMicrotasks();
      expect(source.asked, hasLength(2));
      // Hidden and shown again a minute later: not due, no request.
      bell.visible = false;
      async.elapse(const Duration(minutes: 1));
      bell.visible = true;
      async.flushMicrotasks();
      expect(source.asked, hasLength(2));
      bell.dispose();
    });
  });

  test('never asks before the sign-in was opened', () {
    fakeAsync((async) {
      final source = _Source((ask) => _unseen(3))..unlocked = false;
      final bell = NotificationBell(source, random: Random(1))..update();
      async.elapse(const Duration(hours: 1));
      expect(source.asked, isEmpty);
      source.unlocked = true;
      async.elapse(const Duration(minutes: 16));
      expect(bell.unseen, 3);
      bell.dispose();
    });
  });

  test('waits longer after failures, up to the longest wait', () {
    fakeAsync((async) {
      final source = _Source((ask) => (status: 429, json: null));
      final bell = NotificationBell(source, random: Random(1))..update();
      async.flushMicrotasks();
      expect(source.asked, hasLength(1));
      // 30 min (± 10 %) after the first failure, not 15.
      async.elapse(const Duration(minutes: 20));
      expect(source.asked, hasLength(1));
      async.elapse(const Duration(minutes: 15));
      expect(source.asked, hasLength(2));
      // Many failures later the wait stays near two hours.
      async.elapse(const Duration(hours: 12));
      final before = source.asked.length;
      async.elapse(const Duration(hours: 2, minutes: 15));
      expect(source.asked.length - before, inInclusiveRange(1, 2));
      bell.dispose();
    });
  });

  test('a thrown error counts as a failure and is not fatal', () {
    fakeAsync((async) {
      var fail = true;
      final source = _Source((ask) => fail ? throw StateError('net down') : _unseen(4));
      final bell = NotificationBell(source, random: Random(1))..update();
      async.flushMicrotasks();
      expect(bell.unseen, 0);
      fail = false;
      async.elapse(const Duration(minutes: 35));
      expect(bell.unseen, 4);
      bell.dispose();
    });
  });

  test('signing out stops counting and forgets everything', () async {
    final source = _Source((ask) => switch (ask['action']) {
          'unseen' => _unseen(7),
          _ => (status: 200, json: _page(['1'])),
        });
    final bell = NotificationBell(source, random: Random(1));
    await bell.count();
    await bell.open();
    expect(bell.notices, hasLength(1));
    source.signedIn = false;
    bell.update();
    expect(bell.unseen, 0);
    expect(bell.notices, isEmpty);
    expect(bell.loaded, isFalse);
    expect(bell.available, isFalse);
    bell.dispose();
  });

  test('opening reads the first page, lets the system ask, and clears the count', () async {
    final source = _Source((ask) => switch (ask['action']) {
          'unseen' => _unseen(3),
          _ => (status: 200, json: _page(['1', '2'], more: 'next', read: {'2'})),
        });
    final bell = NotificationBell(source, random: Random(1));
    await bell.count();
    expect(bell.unseen, 3);
    await bell.open();
    expect(bell.unseen, 0);
    expect(bell.loaded, isTrue);
    expect(bell.notices.map((n) => n.id), ['1', '2']);
    expect(bell.notices[1].read, isTrue);
    expect(bell.hasMore, isTrue);
    expect(source.asked.last, {'action': 'inbox'});
    expect(source.userAsked.last, isTrue);
    bell.dispose();
  });

  test('a later page is appended once, without repeats', () async {
    var page = 0;
    final source = _Source((ask) {
      page++;
      return (
        status: 200,
        json: page == 1 ? _page(['1', '2'], more: 'tok') : _page(['2', '3']),
      );
    });
    final bell = NotificationBell(source, random: Random(1));
    await bell.open();
    await Future.wait([bell.loadMore(), bell.loadMore()]);
    expect(source.asked, hasLength(2));
    expect(source.asked.last, {'action': 'inbox', 'more': 'tok'});
    expect(source.userAsked.last, isFalse);
    expect(bell.notices.map((n) => n.id), ['1', '2', '3']);
    expect(bell.hasMore, isFalse);
    bell.dispose();
  });

  test('a later page with nothing new ends the list', () async {
    final source = _Source((ask) => (status: 200, json: _page(['1'], more: 'again')));
    final bell = NotificationBell(source, random: Random(1));
    await bell.open();
    expect(bell.hasMore, isTrue);
    await bell.loadMore();
    expect(bell.hasMore, isFalse);
    await bell.loadMore();
    expect(source.asked, hasLength(2));
    bell.dispose();
  });

  test('says why a page failed, and a retry reads it', () async {
    var status = 429;
    final source = _Source((ask) => (status: status, json: status == 200 ? _page(['1']) : null));
    final bell = NotificationBell(source, random: Random(1));
    await bell.open();
    expect(bell.loaded, isFalse);
    expect(bell.error, contains('Too many requests'));
    status = 500;
    await bell.open();
    expect(bell.error, contains("Couldn't load your notifications"));
    status = 200;
    await bell.open();
    expect(bell.error, isNull);
    expect(bell.notices, hasLength(1));
    bell.dispose();
  });

  test('signed out while the page loads: the answer is dropped', () async {
    final reply = Completer<BellAnswer?>();
    final source = _DelayedSource(reply.future);
    final bell = NotificationBell(source, random: Random(1));
    final opening = bell.open();
    source.signedIn = false;
    bell.update();
    reply.complete((status: 200, json: _page(['1'])));
    await opening;
    expect(bell.notices, isEmpty);
    expect(bell.loaded, isFalse);
    bell.dispose();
  });

  test('a page that is not JSON leaves an error, not a crash', () async {
    final source = _Source((ask) => (status: 200, json: '{oops'));
    final bell = NotificationBell(source, random: Random(1));
    await bell.open();
    expect(bell.loaded, isFalse);
    expect(bell.error, isNotNull);
    expect(bell.loading, isFalse);
    bell.dispose();
  });

  test('an opened notice shows as read and is recorded once', () async {
    final source = _Source((ask) => switch (ask['action']) {
          'read' => (status: 200, json: null),
          _ => (status: 200, json: _page(['1'])),
        });
    final bell = NotificationBell(source, random: Random(1));
    await bell.open();
    final notice = bell.notices.single;
    bell.opened(notice);
    bell.opened(notice);
    await pumpEventQueue();
    expect(bell.notices.single.read, isTrue);
    expect(source.asked.where((a) => a['action'] == 'read').toList(), [
      {'action': 'read', 'record': 'rec1'}
    ]);
    // Already read: nothing more is sent.
    bell.opened(bell.notices.single);
    await pumpEventQueue();
    expect(source.asked.where((a) => a['action'] == 'read'), hasLength(1));
    bell.dispose();
  });

  test('a signed-out source answers null: the list asks to sign in', () async {
    final source = _Source((ask) => null);
    final bell = NotificationBell(source, random: Random(1));
    await bell.open();
    expect(bell.error, contains('Sign in to YouTube'));
    bell.dispose();
  });
}

class _DelayedSource implements BellSource {
  _DelayedSource(this.reply);
  final Future<BellAnswer?> reply;

  @override
  bool signedIn = true;

  @override
  bool unlocked = true;

  int calls = 0;

  @override
  Future<BellAnswer?> bell(Map<String, Object?> ask, {bool userAsked = false}) {
    calls++;
    return reply;
  }
}
