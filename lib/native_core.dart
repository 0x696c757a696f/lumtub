import 'dart:async';
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:math';

import 'package:ffi/ffi.dart';

import 'android_python.dart';
import 'app_log.dart';
import 'ios_python.dart';
import 'js_challenge_plugin.dart';
import 'l10n/l10n.dart';
import 'network_proxy.dart';
import 'yt_dlp_tls.dart';

/// A joined file, or why not, and the stretches (from, to) of the
/// original left out of it.
typedef Joined = ({String? path, String? error, List<(Duration, Duration)> cut});

/// lumtub_core, the Rust library built from native/lumtub_core and
/// shipped next to lumtub.exe. The recommendations, the format policy,
/// the filters (block lists, Shorts, language, bait) and the download
/// dialog's choices need it; without it
/// Lumtub says its install is incomplete (see [missingMessage]).
class NativeCore {
  NativeCore._(this.library)
      : tasteNew = library.lookupFunction<Pointer<Void> Function(Pointer<Uint8>, Size),
            Pointer<Void> Function(Pointer<Uint8>, int)>('lumtub_taste_new'),
        tasteFinalizer =
            NativeFinalizer(library.lookup<NativeFinalizerFunction>('lumtub_taste_free')),
        tasteFree =
            library.lookupFunction<Void Function(Pointer<Void>), void Function(Pointer<Void>)>(
                'lumtub_taste_free'),
        tasteAffinity = library.lookupFunction<Double Function(Pointer<Void>, Pointer<Uint8>, Size),
            double Function(Pointer<Void>, Pointer<Uint8>, int)>('lumtub_taste_affinity'),
        tasteMatch = library.lookupFunction<Double Function(Pointer<Void>, Pointer<Uint8>, Size),
            double Function(Pointer<Void>, Pointer<Uint8>, int)>('lumtub_taste_match'),
        tasteInterest = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Void>, Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Void>, Pointer<Uint8>, int)>('lumtub_taste_interest'),
        tasteTop = library.lookupFunction<Pointer<Utf8> Function(Pointer<Void>, Bool, Uint32),
            Pointer<Utf8> Function(Pointer<Void>, bool, int)>('lumtub_taste_top'),
        titleWords = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_title_words'),
        recommend = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Void>, Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Void>, Pointer<Uint8>, int)>('lumtub_recommend'),
        formatPolicy = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_format_policy'),
        downloadFormats = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_download_formats'),
        downloadChoose = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_download_choose'),
        downloadContainer = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_download_container'),
        updateOffer = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_update_offer'),
        updateScript = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_update_script'),
        updateRunScript = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_update_run_script'),
        updateLaunch = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_update_launch'),
        updateVerify = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_update_verify'),
        redact = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_redact'),
        subtitleCues = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_subtitle_cues'),
        _translationTargets = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_translation_targets'),
        _subtitleLanguage = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_subtitle_language'),
        _captionLines = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_caption_lines'),
        _searchSuggestions = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_search_suggestions'),
        _relayVideo = library.lookupFunction<Pointer<Utf8> Function(Bool, Pointer<Uint8>, Size),
            Pointer<Utf8> Function(bool, Pointer<Uint8>, int)>('lumtub_relay_video'),
        _vttPlan = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_vtt_plan'),
        _vttCues = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_vtt_cues'),
        _vttSplit = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_vtt_split'),
        _captionOffset = library.lookupFunction<
            Int64 Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
            int Function(Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_caption_offset'),
        _captionShifted = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Uint8>, Size, Int64),
            Pointer<Utf8> Function(Pointer<Uint8>, int, int)>('lumtub_caption_shifted'),
        _captionTranslationLines = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
            Pointer<Utf8> Function(
                Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_caption_translation_lines'),
        _looksLike = library.lookupFunction<
            Bool Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
            bool Function(Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_looks_like'),
        _resolved = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_resolved'),
        _edl = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_edl'),
        _channelLengths = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_channel_lengths'),
        _playlistMoves = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_playlist_moves'),
        _quickRequest = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_quick_request'),
        _quickInfo = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_quick_info'),
        _castStart = library.lookupFunction<Uint16 Function(), int Function()>('lumtub_cast_start'),
        _castRegister = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_cast_register'),
        _castLog = library
            .lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>('lumtub_cast_log'),
        _castExpired =
            library.lookupFunction<Bool Function(), bool Function()>('lumtub_cast_expired'),
        _castRenew = library.lookupFunction<Uint32 Function(Pointer<Uint8>, Size),
            int Function(Pointer<Uint8>, int)>('lumtub_cast_renew'),
        hashPrefix = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_hash_prefix'),
        sponsorSegments = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_sponsor_segments'),
        dearrowBranding = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_dearrow_branding'),
        fileSha256 = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_file_sha256'),
        _sevenZipExtract = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_7z_extract'),
        _lastRunBegin = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_last_run_begin'),
        _lastRunEnd =
            library.lookupFunction<Void Function(), void Function()>('lumtub_last_run_end'),
        _vaultSeal = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_vault_seal'),
        _vaultOpen = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_vault_open'),
        youtubeNext = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_youtube_next'),
        spokenLanguage = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_spoken_language'),
        aiLabel = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_ai_label'),
        aiChannels = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_ai_channels'),
        youtubeComments = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_youtube_comments'),
        youtubePosts = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_youtube_posts'),
        liveChat = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_live_chat'),
        youtubeListing = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_youtube_listing'),
        hwDecoders = library.lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>(
            'lumtub_hw_decoders'),
        blockLists = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_lists_in'),
        blockListsTake = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_lists_take'),
        systemProxy = library.lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>(
            'lumtub_system_proxy'),
        pacProxy = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_pac_proxy'),
        relayStart =
            library.lookupFunction<Uint16 Function(), int Function()>('lumtub_relay_start'),
        relayRegister = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_relay_register'),
        relayLog = library
            .lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>('lumtub_relay_log'),
        socksStart = library.lookupFunction<Pointer<Void> Function(Pointer<Uint8>, Size),
            Pointer<Void> Function(Pointer<Uint8>, int)>('lumtub_socks_start'),
        socksPort =
            library.lookupFunction<Uint16 Function(Pointer<Void>), int Function(Pointer<Void>)>(
                'lumtub_socks_port'),
        socksToken = library.lookupFunction<Pointer<Utf8> Function(Pointer<Void>),
            Pointer<Utf8> Function(Pointer<Void>)>('lumtub_socks_token'),
        socksClose =
            library.lookupFunction<Void Function(Pointer<Void>), void Function(Pointer<Void>)>(
                'lumtub_socks_close'),
        youtubePostComments = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
            Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_youtube_post_comments'),
        titleLanguage = library.lookupFunction<Uint32 Function(Pointer<Uint8>, Size),
            int Function(Pointer<Uint8>, int)>('lumtub_title_language'),
        sureLanguage = library.lookupFunction<Uint32 Function(Pointer<Uint8>, Size),
            int Function(Pointer<Uint8>, int)>('lumtub_text_language_sure'),
        looksLikeBait = library.lookupFunction<Bool Function(Pointer<Uint8>, Size),
            bool Function(Pointer<Uint8>, int)>('lumtub_looks_like_bait'),
        isShort = library.lookupFunction<Bool Function(Pointer<Uint8>, Size),
            bool Function(Pointer<Uint8>, int)>('lumtub_is_short'),
        blocksNew = library.lookupFunction<Pointer<Void> Function(Pointer<Uint8>, Size),
            Pointer<Void> Function(Pointer<Uint8>, int)>('lumtub_blocks_new'),
        blocksFinalizer =
            NativeFinalizer(library.lookup<NativeFinalizerFunction>('lumtub_blocks_free')),
        blocksMatch = library.lookupFunction<Bool Function(Pointer<Void>, Pointer<Uint8>, Size),
            bool Function(Pointer<Void>, Pointer<Uint8>, int)>('lumtub_blocks_match'),
        _stringFree =
            library.lookupFunction<Void Function(Pointer<Utf8>), void Function(Pointer<Utf8>)>(
                'lumtub_string_free'),
        danmakuNew = library.lookupFunction<Pointer<Void> Function(Pointer<Uint8>, Size),
            Pointer<Void> Function(Pointer<Uint8>, int)>('lumtub_danmaku_new'),
        danmakuAdd = library.lookupFunction<Uint32 Function(Pointer<Void>, Pointer<Uint8>, Size),
            int Function(Pointer<Void>, Pointer<Uint8>, int)>('lumtub_danmaku_add'),
        danmakuFrame = library.lookupFunction<Pointer<Utf8> Function(Pointer<Void>, Double, Bool),
            Pointer<Utf8> Function(Pointer<Void>, double, bool)>('lumtub_danmaku_frame'),
        danmakuVisible = library.lookupFunction<
            Pointer<Utf8> Function(Pointer<Void>, Double, Double, Bool),
            Pointer<Utf8> Function(Pointer<Void>, double, double, bool)>('lumtub_danmaku_visible'),
        danmakuFree =
            library.lookupFunction<Void Function(Pointer<Void>), void Function(Pointer<Void>)>(
                'lumtub_danmaku_free'),
        _adopt =
            library.lookupFunction<IntPtr Function(Uint32), int Function(int)>('lumtub_tree_adopt'),
        _kill = library.lookupFunction<Bool Function(IntPtr, Uint32), bool Function(int, int)>(
            'lumtub_tree_kill'),
        _close =
            library.lookupFunction<Void Function(IntPtr), void Function(int)>('lumtub_tree_close'),
        _background =
            library.lookupFunction<Bool Function(IntPtr, Uint32), bool Function(int, int)>(
                'lumtub_tree_background'),
        _efficiencyMode = library
            .lookupFunction<Bool Function(Bool), bool Function(bool)>('lumtub_efficiency_mode');

  /// The loaded core, for bindings kept beside their own feature.
  final DynamicLibrary library;
  final Pointer<Void> Function(Pointer<Uint8> json, int length) tasteNew;

  /// Frees a taste once Dart no longer holds it.
  final NativeFinalizer tasteFinalizer;

  /// Frees a taste at once; the finalizer must be detached first.
  final void Function(Pointer<Void> taste) tasteFree;
  final double Function(Pointer<Void> taste, Pointer<Uint8> key, int length) tasteAffinity;
  final double Function(Pointer<Void> taste, Pointer<Uint8> title, int length) tasteMatch;
  final Pointer<Utf8> Function(Pointer<Void> taste, Pointer<Uint8> title, int length) tasteInterest;
  final Pointer<Utf8> Function(Pointer<Void> taste, bool words, int count) tasteTop;
  final Pointer<Utf8> Function(Pointer<Uint8> title, int length) titleWords;
  final Pointer<Utf8> Function(Pointer<Void> taste, Pointer<Uint8> json, int length) recommend;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) formatPolicy;
  final Pointer<Utf8> Function(Pointer<Uint8> info, int length) downloadFormats;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) downloadChoose;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) downloadContainer;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) updateOffer;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) updateScript;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) updateRunScript;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) updateLaunch;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) updateVerify;
  final Pointer<Utf8> Function(Pointer<Uint8> message, int length) redact;

  /// A WebVTT or SRT file's lines as JSON `[[start_ms, end_ms, "text"], …]`.
  final Pointer<Utf8> Function(Pointer<Uint8> source, int length) subtitleCues;
  final Pointer<Utf8> Function(Pointer<Uint8> source, int length) _captionLines;

  final Pointer<Utf8> Function(Pointer<Uint8> request, int length) _subtitleLanguage;

  final Pointer<Utf8> Function(Pointer<Uint8> request, int length) _translationTargets;

  /// The indexes of [targets] (`{code, tags}` of each language subtitles
  /// can be translated into) that none of [languages], the tags of every
  /// subtitle a video lists, is in; null without the core
  /// (crates/lumtub-subtitle/src/subtitle_offer.rs).
  static List<int>? translationTargets(
      List<String> languages, List<({String code, Iterable<String> tags})> targets) {
    final core = instance;
    if (core == null) return null;
    final request = jsonEncode({
      'languages': languages,
      'targets': [
        for (final t in targets) {'code': t.code, 'tags': t.tags.toList()},
      ],
    });
    final answer =
        jsonDecode(core.take(core.withText(request, core._translationTargets)) ?? 'null');
    return answer is List
        ? [
            for (final i in answer)
              if (i is int) i
          ]
        : null;
  }

  /// The code among [uploaded], the uploader's subtitle languages, of the
  /// language [title] and [description] surely read as; null when the text
  /// is not sure or no subtitle is in it, and without the core
  /// (crates/lumtub-extractor/src/subtitle_language.rs).
  static String? subtitleLanguage(List<String> uploaded, String title, String description) {
    final core = instance;
    if (core == null || uploaded.isEmpty) return null;
    final request = jsonEncode({
      'uploaded': uploaded.take(400).toList(),
      // Cut by character, so no half of a surrogate pair is sent.
      'title': String.fromCharCodes(title.runes.take(300)),
      'description': String.fromCharCodes(description.runes.take(500)),
    });
    final answer = jsonDecode(core.take(core.withText(request, core._subtitleLanguage)) ?? 'null');
    return answer is String && answer.isNotEmpty ? answer : null;
  }

  /// The CLDR name of each of [tags] in interface language [ui], in the
  /// same order: null for a tag it cannot name, and all null without a core
  /// that has them (crates/lumtub-subtitle/src/language_names.rs).
  static List<String?> languageNames(String ui, List<String> tags) {
    final none = List<String?>.filled(tags.length, null);
    final core = instance;
    if (core == null || tags.isEmpty) return none;
    try {
      final call = core._languageNames ??= core.library.lookupFunction<
          Pointer<Utf8> Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
          Pointer<Utf8> Function(
              Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_language_names');
      final asked = [for (final t in tags) t.replaceAll('\n', ' ')].join('\n');
      final answer = core
          .take(core.withText(ui, (u, ul) => core.withText(asked, (t, tl) => call(u, ul, t, tl))));
      final names = answer?.split('\n');
      if (names == null || names.length != tags.length) return none;
      return [for (final n in names) n.isEmpty ? null : n];
    } on ArgumentError {
      return none;
    }
  }

  Pointer<Utf8> Function(Pointer<Uint8>, int, Pointer<Uint8>, int)? _languageNames;

  final Pointer<Utf8> Function(
          Pointer<Uint8> original, int length, Pointer<Uint8> translated, int translatedLength)
      _captionTranslationLines;

  /// The lines automatic captions [vtt] show in, as JSON
  /// `[[start_ms, end_ms, sentence, "text"], …]` (crates/lumtub-subtitle/src/caption_lines.rs).
  String? captionLines(String vtt) => take(withText(vtt, _captionLines));

  /// Whether a WebVTT file rolls up line by line like broadcast and
  /// automatic captions (crates/lumtub-subtitle/src/subtitles.rs); null with a
  /// core without it.
  bool? subtitleRolls(String vtt) {
    try {
      final call = _subtitleRolls ??= library.lookupFunction<Bool Function(Pointer<Uint8>, Size),
          bool Function(Pointer<Uint8>, int)>('lumtub_subtitle_rolls');
      return withText(vtt, call);
    } on ArgumentError {
      return null;
    }
  }

  bool Function(Pointer<Uint8>, int)? _subtitleRolls;

  /// YouTube's translation [translated] of automatic captions [original] in
  /// the original's lines, as [captionLines] gives.
  String? captionTranslationLines(String original, String translated) => take(withText(original,
      (o, ol) => withText(translated, (t, tl) => _captionTranslationLines(o, ol, t, tl))));
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) _searchSuggestions;

  /// The suggestions in an answer of YouTube's completion service, as a
  /// JSON list (crates/lumtub-extractor/src/suggestions.rs).
  String? searchSuggestions(List<int> body) => take(withBytes(body, _searchSuggestions));

  final Pointer<Utf8> Function(bool invidious, Pointer<Uint8> body, int length) _relayVideo;

  /// The streams in a Piped or ([invidious]) Invidious answer [body], as
  /// JSON `{"video": [[address, codec, height, bitrate, container, video only]…],
  /// "audio", "muxed", "live", "proxyUrl"?, "error"?}`; null when it is not
  /// a JSON object (crates/lumtub-player/src/relay_video.rs).
  String? relayVideo(bool invidious, List<int> body) =>
      take(withBytes(body, (b, l) => _relayVideo(invidious, b, l)));

  final Pointer<Utf8> Function(Pointer<Uint8> vtt, int length) _vttPlan;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _vttCues;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _vttSplit;

  /// What to translate in a track's own cues, as JSON `{"cues": [[timing,
  /// text]…], "pieces": [[[timing, weight]…]…]}` (crates/lumtub-subtitle/src/vtt.rs).
  String? vttPlan(String vtt) => take(withText(vtt, _vttPlan));

  /// The cues of a track, or the sentences they make, as JSON
  /// `[[timing, text]…]`, for [json] `{"vtt", "sentences", "time", "width"}`.
  String? vttCues(String json) => take(withText(json, _vttCues));

  /// Translations cut like the lines they go beside, for [json]
  /// `[[text, [weight…]]…]`, as JSON `[[piece…]…]`.
  String? vttSplit(String json) => take(withText(json, _vttSplit));
  final int Function(Pointer<Uint8> track, int length, Pointer<Uint8> speech, int speechLength)
      _captionOffset;
  final Pointer<Utf8> Function(Pointer<Uint8> vtt, int length, int by) _captionShifted;

  /// How many milliseconds a track's own captions [track] must move to
  /// start when the automatic captions [speech] hear their words: 0 when
  /// they already do, or too little matches to tell
  /// (crates/lumtub-subtitle/src/caption_sync.rs).
  int captionOffset(String track, String speech) =>
      withText(track, (t, tl) => withText(speech, (s, sl) => _captionOffset(t, tl, s, sl)));

  /// [vtt] with every cue and word time [by] milliseconds later.
  String? captionShifted(String vtt, int by) =>
      take(withText(vtt, (v, l) => _captionShifted(v, l, by)));
  final bool Function(Pointer<Uint8> source, int length, Pointer<Uint8> target, int targetLength)
      _looksLike;

  /// Whether [source] looks to be in [target] already, from its script.
  bool looksLike(String source, String target) =>
      withText(source, (s, sl) => withText(target, (t, tl) => _looksLike(s, sl, t, tl)));
  final Pointer<Utf8> Function(Pointer<Uint8> info, int length, Pointer<Uint8> ask, int askLength)
      _resolved;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _edl;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _playlistMoves;

  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _channelLengths;

  /// One ask of crates/lumtub-extractor/src/channel_lengths.rs, as JSON.
  String? channelLengths(String ask) => take(withText(ask, _channelLengths));

  /// What yt-dlp's answer [info] offers for the rules in [ask], as JSON
  /// (crates/lumtub-player/src/resolved.rs).
  String? resolved(String info, String ask) =>
      take(withText(info, (i, il) => withText(ask, (a, al) => _resolved(i, il, a, al))));

  /// An mpv EDL joining [tracks]: addresses, or a finished live stream's
  /// fragments as `{address, count, seconds, mime}`.
  String? edl(List<Object> tracks) => take(withText(jsonEncode(tracks), _edl));

  /// The `actions` lists for `browse/edit_playlist` that put a YouTube
  /// playlist's entries ([current]: video id and setVideoId, in YouTube's
  /// order) into the order of [wanted], moving the fewest entries; at most
  /// [perRequest] moves in each list.
  List<List<Object?>> playlistMoves(List<(String video, String set)> current, List<String> wanted,
      {int perRequest = 100}) {
    final answer = take(withText(
      jsonEncode({
        'current': [
          for (final (video, set) in current) {'video': video, 'set': set}
        ],
        'wanted': wanted,
        'per_request': perRequest,
      }),
      _playlistMoves,
    ));
    final lists = answer == null ? null : jsonDecode(answer);
    return [
      if (lists is List)
        for (final list in lists)
          if (list is List) list
    ];
  }

  final Pointer<Utf8> Function(Pointer<Uint8> id, int length) _quickRequest;
  final Pointer<Utf8> Function(
          Pointer<Uint8> player, int playerLength, Pointer<Uint8> settings, int settingsLength)
      _quickInfo;

  /// The `/player` request (`body` and `headers`) for a quick start of
  /// [videoId] (crates/lumtub-extractor/src/quick.rs).
  String? quickRequest(String videoId) => take(withText(videoId, _quickRequest));

  /// yt-dlp's answer, as playback reads it, for the `/player` answer
  /// [player] and the format policy [settings]; null when the video cannot
  /// be started that way.
  String? quickInfo(String player, String settings) =>
      take(withText(player, (p, pl) => withText(settings, (s, sl) => _quickInfo(p, pl, s, sl))));

  final int Function() _castStart;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _castRegister;
  final Pointer<Utf8> Function() _castLog;
  final bool Function() _castExpired;
  final int Function(Pointer<Uint8> json, int length) _castRenew;

  /// Whether YouTube refused a cast stream's address and new ones are
  /// wanted.
  bool castExpired() => _castExpired();

  /// Replaces cast stream addresses, `{old: new}`; how many streams took one.
  int castRenew(Map<String, String> addresses) => withText(
      jsonEncode([
        for (final e in addresses.entries) {'old': e.key, 'new': e.value}
      ]),
      _castRenew);

  /// Starts the server that streams videos to TVs on the local network
  /// (crates/lumtub-cast/src/cast.rs) once; its port, or 0.
  int castStart() => _castStart();

  /// Registers a picture and a sound stream to be joined for a TV; the
  /// answer's `path` on the server, or its `error`. Blocks while YouTube is
  /// asked for both files' heads.
  String? castRegister(String json) => take(withText(json, _castRegister));

  /// The cast server's log lines since the last call, as a JSON array.
  String? castLog() => take(_castLog());

  /// The first four hex digits of a video id's SHA-256.
  final Pointer<Utf8> Function(Pointer<Uint8> videoId, int length) hashPrefix;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) sponsorSegments;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) dearrowBranding;
  final Pointer<Utf8> Function(Pointer<Uint8> path, int length) fileSha256;
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) _sevenZipExtract;
  final Pointer<Utf8> Function(Pointer<Uint8> logs, int length) _lastRunBegin;
  final void Function() _lastRunEnd;
  final Pointer<Utf8> Function(Pointer<Uint8> text, int length) _vaultSeal;
  final Pointer<Utf8> Function(Pointer<Uint8> hex, int length) _vaultOpen;

  /// [text] sealed under the key the system keyring keeps, as hex; null
  /// when it could not be sealed. It may wait on the keyring, so run it on
  /// another isolate.
  String? vaultSeal(String text) => take(withText(text, _vaultSeal));

  /// What [vaultSeal] sealed into [hex]; null when it does not open.
  String? vaultOpen(String hex) => take(withText(hex, _vaultOpen));

  /// Related videos and localized text of a YouTube `/next` response.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) youtubeNext;

  /// The spoken language and own title of a YouTube `/player` response.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) spokenLanguage;

  /// Whether a YouTube `/next` response labels the video as made with AI.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) aiLabel;

  /// The channel ids and handles of KillSlop's AI channel list.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) aiChannels;

  /// A page of a YouTube comments response.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) youtubeComments;

  /// Posts of a browse response or a posts tab's HTML.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) youtubePosts;

  /// Chat items of yt-dlp `live_chat` lines.
  final Pointer<Utf8> Function(Pointer<Uint8> lines, int length) liveChat;

  /// Entries and next token of a YouTube search or browse response.
  final Pointer<Utf8> Function(Pointer<Uint8> body, int length) youtubeListing;

  /// The graphics adapter and the tallest picture it decodes per codec.
  final Pointer<Utf8> Function() hwDecoders;

  /// The block lists in use, as JSON `{version, built, downloaded, lists}`:
  /// a newer signed download in the folder of `{folder}`, else those under
  /// lists/ the library was built with (crates/lumtub-extractor/src/lists_update.rs).
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) blockLists;

  /// Checks a downloaded lists.json `{file, signature, folder}` and keeps it
  /// when newer: `{version, lists, records, newer}` or `{error}`.
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) blockListsTake;

  /// Windows' proxy setting as JSON `{enabled, server, pac}`; null elsewhere.
  final Pointer<Utf8> Function() systemProxy;

  /// The proxy a PAC script names, as JSON `{proxy}` or `{error}`; blocks
  /// while the script is fetched.
  final Pointer<Utf8> Function(Pointer<Uint8> url, int length) pacProxy;

  /// Starts the chunked relay (crates/lumtub-player/src/relay.rs) once; its
  /// port, or 0.
  final int Function() relayStart;

  /// The relay's loopback address for a stream, or null.
  final Pointer<Utf8> Function(Pointer<Uint8> json, int length) relayRegister;

  /// The relay's log lines since the last call, as a JSON array.
  final Pointer<Utf8> Function() relayLog;

  /// Starts a SOCKS bridge (crates/lumtub-net/src/socks.rs); null when the
  /// URL is not a SOCKS proxy or it cannot listen.
  final Pointer<Void> Function(Pointer<Uint8> url, int length) socksStart;
  final int Function(Pointer<Void> bridge) socksPort;

  /// The password a bridge asks its clients for.
  final Pointer<Utf8> Function(Pointer<Void> bridge) socksToken;

  /// Stops a bridge and frees it.
  final void Function(Pointer<Void> bridge) socksClose;

  /// The comment section token of a community post's HTML.
  final Pointer<Utf8> Function(Pointer<Uint8> html, int length) youtubePostComments;

  /// The place in ExploreLanguage of the language a title reads as.
  final int Function(Pointer<Uint8> title, int length) titleLanguage;

  /// The place in ExploreLanguage of the language a text surely reads as;
  /// 0xFFFFFFFF when its reading is not sure.
  final int Function(Pointer<Uint8> text, int length) sureLanguage;
  final bool Function(Pointer<Uint8> title, int length) looksLikeBait;
  final bool Function(Pointer<Uint8> json, int length) isShort;
  final Pointer<Void> Function(Pointer<Uint8> json, int length) blocksNew;

  /// Frees block lists once Dart no longer holds them.
  final NativeFinalizer blocksFinalizer;
  final bool Function(Pointer<Void> blocks, Pointer<Uint8> json, int length) blocksMatch;
  final void Function(Pointer<Utf8>) _stringFree;

  /// 弹幕 laid out in Rust (see crates/lumtub-player/src/danmaku.rs).
  final Pointer<Void> Function(Pointer<Uint8> settings, int length) danmakuNew;
  final int Function(Pointer<Void> danmaku, Pointer<Uint8> messages, int length) danmakuAdd;
  final Pointer<Utf8> Function(Pointer<Void> danmaku, double nowMs, bool forget) danmakuFrame;

  /// The messages on screen at some moment from fromMs to toMs.
  final Pointer<Utf8> Function(Pointer<Void> danmaku, double fromMs, double toMs, bool forget)
      danmakuVisible;
  final void Function(Pointer<Void> danmaku) danmakuFree;
  final int Function(int pid) _adopt;
  final bool Function(int job, int pid) _background;
  final bool Function(bool on) _efficiencyMode;

  /// Windows' efficiency mode for Lumtub itself: lower clocks, efficient
  /// cores. For while it is hidden and not playing.
  static void efficiencyMode(bool on) => instance?._efficiencyMode(on);

  /// Tells the core the language YouTube is asked in ([youtubeHl]), so it
  /// reads the counts YouTube writes in it ("1,2 Mio.", "35 B" in Turkish).
  static void tellLanguage(String hl) {
    final core = instance;
    if (core == null) return;
    try {
      final call = core._setLanguage;
      core.withText(hl, call);
    } catch (e) {
      logWarn('The core cannot be told the language: $e');
    }
  }

  /// 跟读录音: starts recording the microphone (crates/lumtub-learning/src/
  /// mic.rs). Null when it did, else why not. Blocks until the microphone
  /// is open, so run it on another isolate.
  static String? micStart() {
    final core = instance;
    if (core == null) return 'the Lumtub core is missing';
    final call = core._micStart;
    final answer = core.take(call());
    if (answer == null) return null;
    return (jsonDecode(answer) as Map)['error']?.toString() ?? answer;
  }

  /// Stops recording and writes the take to [path] as WAV: how many
  /// seconds it is, or why there is none.
  static ({double? seconds, String? error}) micStop(String path) {
    final core = instance;
    if (core == null) return (seconds: null, error: 'the Lumtub core is missing');
    final call = core._micStop;
    final answer = jsonDecode(core.take(core.withText(path, call)) ?? '{}') as Map;
    return (seconds: (answer['seconds'] as num?)?.toDouble(), error: answer['error']?.toString());
  }

  /// Writes [parts] (ShadowTake.part: each line as the video says it,
  /// then the take) as one WAV file at [out]: how many seconds it is, or
  /// why it could not. It reads and writes files, so run it on another
  /// isolate.
  static ({double? seconds, String? error}) micJoin(List<Map<String, Object>> parts, String out,
      {double gap = 0.8}) {
    final core = instance;
    if (core == null) return (seconds: null, error: 'the Lumtub core is missing');
    final call = core._micJoin;
    final answer = jsonDecode(
        core.take(core.withText(jsonEncode({'parts': parts, 'gap': gap, 'out': out}), call)) ??
            '{}') as Map;
    return (seconds: (answer['seconds'] as num?)?.toDouble(), error: answer['error']?.toString());
  }

  /// 跟读打分 (shadow_score.rs): how close the take at [take] is to the
  /// last [seconds] of [original], both WAV files, and both drawn:
  /// `{score, pitch, rhythm, seconds, original: {peaks, pitch}, take}` or
  /// `{error}`. [tonal] for tone and pitch-accent languages, where pitch
  /// counts more. It reads files, so run it on another isolate.
  static Map<String, Object?> shadowCompare(String original, double seconds, String take,
      {bool tonal = false}) {
    final core = instance;
    if (core == null) return {'error': 'the Lumtub core is missing'};
    final answer = jsonDecode(core.take(core.withText(
            jsonEncode({'original': original, 'seconds': seconds, 'take': take, 'tonal': tonal}),
            core._shadowCompare)) ??
        '{}');
    return answer is Map<String, Object?> ? answer : {'error': 'no answer'};
  }

  /// Writes an Anki package as [package] describes (anki.rs): null, or
  /// why it could not. It reads and writes files, so run it on another
  /// isolate.
  static String? ankiPackage(Map<String, Object?> package) {
    final core = instance;
    if (core == null) return 'the Lumtub core is missing';
    final call = core._ankiPackage;
    final answer = jsonDecode(core.take(core.withText(jsonEncode(package), call)) ?? '{}') as Map;
    return answer['error']?.toString();
  }

  /// [b], another device's copy of the learning store [kind]
  /// (learning_sync.rs), merged into [a]: the merged document and the keys
  /// whose data changed; null without the core. Linear in the two
  /// documents, so run a big one on another isolate.
  static ({Object? doc, List<String> changed})? learningMerge(String kind, Object? a, Object? b) {
    final core = instance;
    if (core == null) return null;
    final answer = core._answer(
        core.take(core.withText(jsonEncode({'kind': kind, 'a': a, 'b': b}), core._learningMerge)));
    if (answer['error'] != null) return null;
    return (doc: answer['doc'], changed: [for (final k in answer['changed'] as List? ?? []) '$k']);
  }

  /// A backup step (learning_backup.rs): writes or reads the backup file.
  /// It reads and writes files, so run it on another isolate.
  static Map<String, Object?> learningBackup(Map<String, Object?> request) =>
      _learningCall(request, (core) => core._learningBackup);

  /// A sync step (sync_folder.rs): finds the folder's key, or syncs with
  /// it. It waits on the network, so run it on another isolate.
  static Map<String, Object?> learningSync(Map<String, Object?> request) =>
      _learningCall(request, (core) => core._learningSync);

  static Map<String, Object?> _learningCall(Map<String, Object?> request,
      Pointer<Utf8> Function(Pointer<Uint8>, int) Function(NativeCore core) call) {
    final core = instance;
    if (core == null) return {'error': missingMessage, 'code': 'core'};
    final Pointer<Utf8> Function(Pointer<Uint8>, int) function;
    try {
      function = call(core);
    } on ArgumentError {
      return {'error': missingMessage, 'code': 'core'};
    }
    final answer = core.take(core.withText(jsonEncode(request), function));
    final json = answer == null ? null : jsonDecode(answer);
    return json is Map<String, Object?> ? json : {'error': 'no answer', 'code': 'internal'};
  }

  /// The words of a word list (`{language, list}`) or of Anki fields
  /// (`{language, fields}`), cleaned of tags, sounds, furigana and
  /// articles, each once; null without the core or when the request does
  /// not parse. Linear in its length, so run it on another isolate.
  static List<String>? knownWords(Map<String, Object?> request) {
    final core = instance;
    if (core == null) return null;
    final answer =
        jsonDecode(core.take(core.withText(jsonEncode(request), core._knownWords)) ?? '{}');
    if (answer case {'words': final List<Object?> words}) return words.whereType<String>().toList();
    return null;
  }

  /// The words and levels of a word list whose second column is a level
  /// (word_import.rs `levels_of_list`); null without the core. Linear in
  /// its length, so run it on another isolate.
  static List<(String, int)>? wordLevels(String language, String list) {
    final core = instance;
    if (core == null) return null;
    final answer = jsonDecode(core.take(core.withText(
            jsonEncode({'language': language, 'list': list, 'levels': true}), core._knownWords)) ??
        '{}');
    if (answer case {'levels': final List<Object?> levels}) {
      return [
        for (final pair in levels)
          if (pair case [final String word, final int level]) (word, level)
      ];
    }
    return null;
  }

  /// A model's reply to AI 讲这句 read into the explanation's JSON shape
  /// (sentence_explanation.rs); null without the core.
  static Map<String, Object?>? sentenceExplanation(String reply) {
    final core = instance;
    if (core == null) return null;
    final answer = jsonDecode(core.take(core.withText(reply, core._sentenceExplanation)) ?? '{}');
    return answer is Map<String, Object?> ? answer : null;
  }

  final bool Function(int job, int code) _kill;
  final void Function(int job) _close;

  /// The library, or null when it is not there or too old.
  /// LUMTUB_CORE_DLL points at another copy (tests and `flutter run`).
  static final NativeCore? instance = _load();

  /// Where the library was loaded from; null on Android, where it is
  /// loaded by name, or when it is not loaded.
  static String? get path {
    instance;
    return _path;
  }

  static String? _path;

  static String get fileName => Platform.isWindows
      ? 'lumtub_core.dll'
      : Platform.isMacOS
          ? 'liblumtub_core.dylib'
          : 'liblumtub_core.so';

  /// What Lumtub says when the library is missing.
  static String get missingMessage => tr(
      'This install is incomplete: {0} is missing, so recommendations and blocking are off and quality uses the defaults. Please reinstall Lumtub.',
      [fileName]);

  static NativeCore? _load() {
    // Android loads it by name from the APK's lib/<abi>/.
    if (Platform.isAndroid) {
      try {
        final core = NativeCore._(DynamicLibrary.open(fileName));
        AppLog.nativeRedact =
            (message) => core.take(core.withText(message, core.redact)) ?? message;
        return core;
      } catch (e) {
        logWarn('Could not load $fileName: $e');
        return null;
      }
    }
    final paths = [
      if (Platform.environment['LUMTUB_CORE_DLL'] case final path? when path.isNotEmpty) path,
      '${File(Platform.resolvedExecutable).parent.path}${Platform.pathSeparator}$fileName',
      // The Linux bundle keeps its libraries in lib/.
      if (Platform.isLinux) '${File(Platform.resolvedExecutable).parent.path}/lib/$fileName',
      // The macOS app keeps it in Contents/Frameworks.
      if (Platform.isMacOS)
        '${File(Platform.resolvedExecutable).parent.parent.path}/Frameworks/$fileName',
      // The iOS app keeps it as a framework in Frameworks, next to the program.
      if (Platform.isIOS)
        '${File(Platform.resolvedExecutable).parent.path}/Frameworks/LumtubCore.framework/LumtubCore',
    ];
    for (final path in paths) {
      if (!File(path).existsSync()) continue;
      try {
        final core = NativeCore._(DynamicLibrary.open(path));
        AppLog.nativeRedact =
            (message) => core.take(core.withText(message, core.redact)) ?? message;
        _path = File(path).absolute.path;
        return core;
      } catch (e) {
        logWarn('Could not load $path: $e');
      }
    }
    return null;
  }

  /// The SHA-256 of the file at [path] in hex; null without the core or when
  /// it cannot be read. It blocks, so run it on another isolate.
  static String? fileSha256Of(String path) {
    final core = instance;
    return core?.take(core.withText(path, core.fileSha256));
  }

  /// Starts this run's crash record in the [logs] folder and says what
  /// ended the last run when it did not exit normally: the core's panic,
  /// or the exception, module and stack from the crash dump the Windows
  /// runner left. Null after a normal exit. It reads files, so run it on
  /// another isolate.
  static String? lastRunBegin(String logs) {
    final core = instance;
    return core?.take(core.withText(logs, core._lastRunBegin));
  }

  /// This run is ending normally: the next start has nothing to report.
  static void lastRunEnd() => instance?._lastRunEnd();

  /// Copies the file called [name] (in any folder of the 7z [archive]) to
  /// the new file [out]. Returns null when it did, else why not. It blocks,
  /// so run it on another isolate.
  static String? extract7zFile(String archive, String name, String out) {
    final core = instance;
    if (core == null) return 'the native core is missing';
    final answer = core.take(core.withText(
        jsonEncode({'archive': archive, 'name': name, 'out': out}), core._sevenZipExtract));
    if (answer == null) return 'no answer from the native core';
    final error = (jsonDecode(answer) as Map<String, dynamic>)['error'];
    return error?.toString();
  }

  /// What the GPU decodes in hardware as JSON; null without the core or
  /// off Windows. It creates a Direct3D device, so run it on another isolate.
  static String? hwDecodersNow() {
    final core = instance;
    return core?.take(core.hwDecoders());
  }

  /// Processor time this process has used, libmpv's decoding included, in
  /// milliseconds; null without the core.
  static int? processCpuMs() {
    final core = instance;
    if (core == null) return null;
    try {
      return (core._processCpu ??= core.library
          .lookupFunction<Uint64 Function(), int Function()>('lumtub_process_cpu_ms'))();
    } on ArgumentError {
      return null;
    }
  }

  int Function()? _processCpu;

  /// Chinese [text], translated from [original] (empty when unknown), in
  /// the Catholic Church's wording (crates/lumtub-subtitle/src/church_words.rs):
  /// [variant] 0 simplified, 1 Taiwan, 2 Hong Kong, plus 4 for the Byzantine
  /// rite. Null when nothing changes or without a core that has it.
  String? churchWords(String text, {required int variant, String original = ''}) {
    try {
      final call = _churchWords ??= library.lookupFunction<
          Pointer<Utf8> Function(Uint32, Pointer<Uint8>, Size, Pointer<Uint8>, Size),
          Pointer<Utf8> Function(
              int, Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_church_words');
      return take(
          withText(text, (t, tl) => withText(original, (o, ol) => call(variant, t, tl, o, ol))));
    } on ArgumentError {
      return null;
    }
  }

  Pointer<Utf8> Function(int, Pointer<Uint8>, int, Pointer<Uint8>, int)? _churchWords;

  /// Joins a downloaded picture and sound without ffmpeg, as [request]
  /// (`{video, audio, out, container, subtitles, title, cover, cut}`, see
  /// JoinRequest) asks; the path written and the stretches left out, or
  /// why not. It reads and writes the whole video, so run it on another
  /// isolate.
  static Joined join(Map<String, Object?> request) {
    const none = <(Duration, Duration)>[];
    final core = instance;
    if (core == null) return (path: null, error: 'lumtub_core is missing', cut: none);
    try {
      final call = core._join ??= core.library.lookupFunction<
          Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_join');
      final answer = core.take(core.withText(jsonEncode(request), call));
      final map = answer == null ? null : jsonDecode(answer);
      if (map is Map && map['path'] is String) {
        final cut = [
          for (final c in (map['cut'] as List? ?? const []).whereType<List<Object?>>())
            if (c case [final int from, final int to])
              (Duration(milliseconds: from), Duration(milliseconds: to)),
        ];
        return (path: map['path'] as String, error: null, cut: cut);
      }
      return (
        path: null,
        error: map is Map ? '${map['error']}' : 'the files could not be joined',
        cut: none
      );
    } on ArgumentError {
      return (path: null, error: 'lumtub_core is too old to join files', cut: none);
    } on FormatException {
      return (path: null, error: 'lumtub_core is too old to join files', cut: none);
    }
  }

  /// [audio] (WebM or fragmented MP4) cut into parts of about [every],
  /// named [stem] plus a number, by copying whole clusters or fragments;
  /// each part's file and start, or why not. Run it on another isolate.
  static ({List<({String path, double start})>? parts, String? error}) cutAudio(
      String audio, String stem, Duration every) {
    final core = instance;
    if (core == null) return (parts: null, error: 'lumtub_core is missing');
    try {
      final call = core._cutAudio ??= core.library.lookupFunction<
          Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_cut_audio');
      final answer = core.take(core.withText(
          jsonEncode({'input': audio, 'stem': stem, 'every': every.inMilliseconds / 1000}), call));
      final map = answer == null ? null : jsonDecode(answer);
      if (map is Map && map['parts'] is List) {
        return (
          parts: [
            for (final p in (map['parts'] as List).cast<Map<String, dynamic>>())
              (path: p['path'] as String, start: (p['start'] as num).toDouble())
          ],
          error: null
        );
      }
      return (parts: null, error: map is Map ? '${map['error']}' : 'the audio could not be cut');
    } on ArgumentError {
      return (parts: null, error: 'lumtub_core is too old to cut audio');
    }
  }

  /// Whether this core can [join] files.
  /// What each host's TLS last agreed on, newest first; empty before any
  /// HTTPS connection, or with a core that does not keep it.
  static List<TlsSeen> tlsSeen() {
    final core = instance;
    if (core == null || !core.library.providesSymbol('lumtub_tls_seen')) return const [];
    final seen = core.library
        .lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>('lumtub_tls_seen');
    try {
      final list = jsonDecode(core.take(seen()) ?? '[]') as List;
      return [for (final entry in list.whereType<Map<Object?, Object?>>()) TlsSeen.fromJson(entry)];
    } catch (_) {
      return const [];
    }
  }

  /// The certificate authorities [roots] (`system`, `mozilla`, `google`)
  /// names, less those of the countries in [restrict], as PEM text; with
  /// `pinned`, the roots holding Google's pinned keys. Null with none to
  /// give or a core without it.
  static String? rootsPem(String roots, {List<String> restrict = const []}) {
    if (restrict.isNotEmpty) roots = '$roots:${restrict.join(',')}';
    final core = instance;
    if (core == null || !core.library.providesSymbol('lumtub_roots_pem')) return null;
    final pem = core.library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
        Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_roots_pem');
    return core.withBytes(utf8.encode(roots), (p, n) => core.take(pem(p, n)));
  }

  /// The checks the TLS outside the core makes, as JSON text: Google's
  /// key pins (`hosts`, `keys`, `bad`, `until`; no keys once they expired
  /// or when not [pinned]), the trust policy's `distrust` and the keys of
  /// [restrict]'s roots (`restricted`). Null with a core without them.
  static String? tlsChecks({required bool pinned, List<String> restrict = const []}) {
    final core = instance;
    if (core == null || !core.library.providesSymbol('lumtub_tls_checks')) return null;
    final checks = core.library.lookupFunction<Pointer<Utf8> Function(Bool, Pointer<Uint8>, Size),
        Pointer<Utf8> Function(bool, Pointer<Uint8>, int)>('lumtub_tls_checks');
    return core.withBytes(
        utf8.encode(restrict.join(',')), (p, n) => core.take(checks(pinned, p, n)));
  }

  /// Checks the signed trust policy [json] with its [signature] and takes it
  /// when it is newer than the one in force: JSON text
  /// `{ok, newer, version, error}`. Null with a core without it.
  static Map<String, dynamic>? trustPolicy(List<int> json, List<int> signature) {
    final core = instance;
    if (core == null || !core.library.providesSymbol('lumtub_trust_policy')) return null;
    final take = core.library.lookupFunction<
        Pointer<Utf8> Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
        Pointer<Utf8> Function(Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_trust_policy');
    final answer = core.withBytes(
        json, (j, jl) => core.withBytes(signature, (s, sl) => core.take(take(j, jl, s, sl))));
    final decoded = answer == null ? null : jsonDecode(answer);
    return decoded is Map<String, dynamic> ? decoded : null;
  }

  /// Whether the Ed448 [signature] (RFC 8032, no context string) holds
  /// for [message] under the public [key]; null without the core.
  static bool? ed448Verify(List<int> key, List<int> message, List<int> signature) {
    final core = instance;
    if (core == null || !core.library.providesSymbol('lumtub_ed448_verify')) return null;
    final verify = core.library.lookupFunction<
        Int32 Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size, Pointer<Uint8>, Size),
        int Function(Pointer<Uint8>, int, Pointer<Uint8>, int, Pointer<Uint8>, int)>(
      'lumtub_ed448_verify',
    );
    return core.withBytes(
        key,
        (k, kl) => core.withBytes(message,
            (m, ml) => core.withBytes(signature, (s, sl) => verify(k, kl, m, ml, s, sl) == 1)));
  }

  static bool get canJoin => instance?.library.providesSymbol('lumtub_join') ?? false;

  Pointer<Utf8> Function(Pointer<Uint8>, int)? _join;

  /// Whether this core can record a live stream.
  static bool get canRecord => instance?.library.providesSymbol('lumtub_record_start') ?? false;

  final _jsonCalls = <String, Pointer<Utf8> Function(Pointer<Uint8>, int)>{};

  /// Calls [symbol], one of the core's exports taking JSON and answering
  /// JSON (Wander's and the postcards': wander.rs, wander_fetch.rs,
  /// postcard.rs), with [request]; `{error}` when the core lacks it.
  /// `lumtub_wander_fetch` waits on the network: run it on another
  /// isolate.
  static Map<String, dynamic> jsonCall(String symbol, Map<String, Object?> request) {
    final core = instance;
    if (core == null || !core.library.providesSymbol(symbol)) {
      return const {'error': 'lumtub_core does not have this'};
    }
    final call = core._jsonCalls[symbol] ??= core.library.lookupFunction<
        Pointer<Utf8> Function(Pointer<Uint8>, Size),
        Pointer<Utf8> Function(Pointer<Uint8>, int)>(symbol);
    return core._answer(core.take(core.withText(jsonEncode(request), call)));
  }

  Map<String, dynamic> _answer(String? text) {
    final map = text == null ? null : jsonDecode(text);
    return map is Map<String, dynamic> ? map : const {};
  }

  /// Starts recording a live stream's [video] and [audio] addresses (of
  /// numbered fragments) into `stem.live-video.part` and
  /// `stem.live-audio.part`; the recording's id, or why not.
  ({int? id, String? error}) recordStart(
      {required String video,
      required String audio,
      required String stem,
      String? userAgent,
      String? proxy}) {
    Map<String, Object?> target(String url) => {
          'url': url,
          'size': 0,
          if (userAgent != null) 'user_agent': userAgent,
          if (proxy != null) 'proxy': proxy,
          'live': 'record'
        };
    final call = _recordStart;
    final map = _answer(take(withText(
        jsonEncode({'video': target(video), 'audio': target(audio), 'stem': stem}), call)));
    return map['id'] is int
        ? (id: map['id'] as int, error: null)
        : (id: null, error: '${map['error'] ?? 'the recording could not start'}');
  }

  /// How recording [id] goes: `bytes`, `seconds`, `running`, `renew` (an
  /// address expired), `error`, and `log` lines; empty for no such one.
  Map<String, dynamic> recordState(int id) {
    final call = _recordState;
    return _answer(take(call(id)));
  }

  /// New addresses for recording [id].
  bool recordRenew(int id, String video, String audio) {
    final call = _recordRenew;
    return withText(jsonEncode({'id': id, 'video': video, 'audio': audio}), call);
  }

  /// Stops recording [id] once its files are written; why a stream failed,
  /// or null. It waits for the fragments being fetched, so run it on
  /// another isolate.
  static String? recordStop(int id) {
    final core = instance;
    if (core == null) return 'lumtub_core is missing';
    final call = core._recordStop;
    final error = core._answer(core.take(call(id)))['error'];
    return error == null ? null : '$error';
  }

  late final _failure = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_failure');
  late final _messageIs = library.lookupFunction<Bool Function(Uint32, Pointer<Uint8>, Size),
      bool Function(int, Pointer<Uint8>, int)>('lumtub_message_is');

  /// What went wrong, read from yt-dlp's, libmpv's or a request's text
  /// (crates/lumtub-extractor/src/failure.rs): [request] is `{ask: classify,
  /// messages}`, `{ask: error, text, types}` or `{ask: download, text}`.
  Map<String, dynamic> failure(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _failure)));

  /// Whether one libmpv or yt-dlp [message] passes [test]; it runs for each
  /// message libmpv logs, so it takes no JSON.
  bool messageIs(MessageTest test, String message) =>
      withText(message, (bytes, length) => _messageIs(test.index, bytes, length));

  late final Pointer<Utf8> Function(Pointer<Uint8> answer, int length) playerFacts =
      library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_player_facts');
  late final Pointer<Utf8> Function(Pointer<Uint8> answer, int length) playerWhy =
      library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_player_why');
  late final Pointer<Utf8> Function(Pointer<Uint8> request, int length) listingFacts =
      library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_listing_facts');

  late final Pointer<Utf8> Function(Pointer<Uint8> bytes, int length) subscriptionImport =
      library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_subscription_import');

  late final Pointer<Utf8> Function(Pointer<Uint8> request, int length) releaseUpdated =
      library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_release_updated');

  late final Pointer<Utf8> Function(Pointer<Uint8> html, int length) postPageFacts =
      library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
          Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_post_page_facts');

  late final _streamPick = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_stream_pick');

  /// Which streams play when Lumtub picks them itself (live above 1080p,
  /// live HLS, Piped and Invidious): the JSON [request] of
  /// crates/lumtub-player/src/stream_pick.rs, answered as a map.
  Map<String, dynamic> streamPick(String request) => _answer(take(withText(request, _streamPick)));

  late final _subtitleFonts = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_subtitle_fonts');

  /// Which font draws a subtitle line where libass has no fallback: the
  /// JSON [request] of crates/lumtub-subtitle/src/subtitle_fonts.rs.
  Map<String, dynamic> subtitleFonts(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _subtitleFonts)));

  late final _subtitleRows = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_subtitle_rows');

  /// The subtitle list's rows: the JSON [request] of
  /// crates/lumtub-subtitle/src/subtitle_rows.rs, a whole track in one call.
  Map<String, dynamic> subtitleRows(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _subtitleRows)));

  late final _studyFlow = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_study_flow');

  /// 精学 stretches and parts of lines: the JSON [request] of
  /// crates/lumtub-learning/src/study_flow.rs, a whole track in one call.
  Map<String, dynamic> studyFlow(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _studyFlow)));

  late final _wordChances = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_word_chances');

  /// The chance each word is known: the JSON [request] of
  /// crates/lumtub-learning/src/word_chance.rs, many words in one call.
  Map<String, dynamic> wordChances(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _wordChances)));

  late final _level = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_level');

  /// How hard a video is for the learner: the JSON [request] of
  /// crates/lumtub-learning/src/level.rs, a whole video in one call.
  Map<String, dynamic> level(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _level)));

  late final _scrobble = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_scrobble');

  /// Which song a video is: the JSON [request] of
  /// crates/lumtub-player/src/scrobble.rs.
  Map<String, dynamic> scrobble(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _scrobble)));

  late final _feedMix = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_feed_mix');

  /// One page of the home feed's lanes: the JSON [request] of
  /// crates/lumtub-discover/src/feed_mix.rs.
  Map<String, dynamic> feedMix(Map<String, Object?> request) =>
      _answer(take(withText(jsonEncode(request), _feedMix)));

  Pointer<Utf8> Function(Pointer<Uint8>, int)? _cutAudio;
  // Looked up once, when first used: a core without them still loads.
  late final _setLanguage = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_set_language');
  late final _micStart = library
      .lookupFunction<Pointer<Utf8> Function(), Pointer<Utf8> Function()>('lumtub_mic_start');
  late final _micStop = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_mic_stop');
  late final _micJoin = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_mic_join');
  late final _sentenceExplanation = library.lookupFunction<
      Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_sentence_explanation');
  late final _knownWords = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_known_words');
  late final _learningMerge = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_learning_merge');
  late final _learningBackup = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_learning_backup');
  late final _learningSync = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_learning_sync');
  late final _ankiPackage = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_anki_package');
  late final _recordStart = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_record_start');
  late final _recordState =
      library.lookupFunction<Pointer<Utf8> Function(Uint64), Pointer<Utf8> Function(int)>(
          'lumtub_record_state');
  late final _recordRenew = library.lookupFunction<Bool Function(Pointer<Uint8>, Size),
      bool Function(Pointer<Uint8>, int)>('lumtub_record_renew');
  late final _recordStop =
      library.lookupFunction<Pointer<Utf8> Function(Uint64), Pointer<Utf8> Function(int)>(
          'lumtub_record_stop');

  late final _shadowCompare = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_shadow_compare');
  late final _streamsLoad = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_streams_load');
  late final _streamsTake = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_streams_take');

  /// Whether this core reads the signed `streams.json` (stream_config.rs).
  bool get hasStreamConfig => library.providesSymbol('lumtub_streams_take');

  /// Uses the `streams.json` kept in [folder] when newer than what is in
  /// use; answers `{version, ytDlpClients, client}` of what is in use.
  Map<String, dynamic> streamsLoad(String folder) =>
      _answer(take(withText(jsonEncode({'folder': folder}), _streamsLoad)));

  /// Takes the downloaded [file] with its [signature] when newer, keeping
  /// it in [folder]; answers `{version, newer}` or `{error}`.
  Map<String, dynamic> streamsTake(
          {required String file, required String signature, required String folder}) =>
      _answer(take(withText(
          jsonEncode({'file': file, 'signature': signature, 'folder': folder}), _streamsTake)));

  Pointer<Utf8> Function(Pointer<Uint8>, int, Pointer<Uint8>, int)? _pot;

  /// One step of making a PO token (crates/lumtub-extractor/src/pot.rs), with
  /// its answer; `{error}` when it failed or the core lacks it. Some steps
  /// wait on the network, so run it on another isolate.
  static Map<String, dynamic> pot(String step, Map<String, Object?> request) {
    final core = instance;
    if (core == null || !core.library.providesSymbol('lumtub_pot')) {
      return const {'error': 'lumtub_core cannot make PO tokens'};
    }
    final call = core._pot ??= core.library.lookupFunction<
        Pointer<Utf8> Function(Pointer<Uint8>, Size, Pointer<Uint8>, Size),
        Pointer<Utf8> Function(Pointer<Uint8>, int, Pointer<Uint8>, int)>('lumtub_pot');
    final answer = core._answer(core.take(core.withText(
        step, (s, sl) => core.withText(jsonEncode(request), (j, jl) => call(s, sl, j, jl)))));
    return answer.isEmpty ? const {} : answer;
  }

  Pointer<Utf8> Function(Pointer<Uint8>, int)? _resolveNext;

  /// The next way of asking yt-dlp for a video in a lane of [situation]
  /// (crates/lumtub-player/src/resolve_order.rs); null when the lane is done
  /// or the core lacks it. Microseconds: fine on the UI isolate.
  String? resolveNext(Map<String, Object?> situation) {
    if (!library.providesSymbol('lumtub_resolve_next')) return null;
    final call = _resolveNext ??= library.lookupFunction<
        Pointer<Utf8> Function(Pointer<Uint8>, Size),
        Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_resolve_next');
    final answer = take(withText(jsonEncode(situation), call));
    if (answer == null) return null;
    return switch (jsonDecode(answer)) {
      {'way': final String way} => way,
      _ => null,
    };
  }

  /// For learning/video_words.dart, on its own isolate.
  late final wordCoverage = library.lookupFunction<Pointer<Utf8> Function(Pointer<Uint8>, Size),
      Pointer<Utf8> Function(Pointer<Uint8>, int)>('lumtub_word_coverage');

  /// Calls [call] with [text] as UTF-8 in native memory.
  T withText<T>(String text, T Function(Pointer<Uint8> bytes, int length) call) =>
      withBytes(utf8.encode(text), call);

  /// Calls [call] with UTF-8 [bytes] in native memory, such as a response
  /// body as it came, so a megabyte page is not decoded and encoded again.
  T withBytes<T>(List<int> bytes, T Function(Pointer<Uint8> bytes, int length) call) {
    final buffer = malloc<Uint8>(max(1, bytes.length));
    try {
      buffer.asTypedList(bytes.length).setAll(0, bytes);
      return call(buffer, bytes.length);
    } finally {
      malloc.free(buffer);
    }
  }

  /// The text [value] holds, which it frees; null for a null pointer.
  String? take(Pointer<Utf8> value) {
    if (value == nullptr) return null;
    try {
      return value.toDartString();
    } finally {
      _stringFree(value);
    }
  }
}

/// [process] and everything it starts (yt-dlp's Deno), kept in
/// a job object: [kill] ends all of them, and whatever is still running
/// when [process] exits, or when Lumtub itself exits or crashes, ends too.
/// Without lumtub_core.dll it is [process] alone.
class ProcessTree implements Process {
  ProcessTree._(this._process, this._job) {
    unawaited(_process.exitCode.then((_) => _release(), onError: (_) => _release()));
  }

  /// Starts [executable] like [Process.start] and puts it in its own tree.
  /// A [background] tree runs below normal priority, its first process in
  /// Windows' efficiency mode: for downloads, which nobody waits on.
  static Future<Process> start(String executable, List<String> arguments,
      {Map<String, String>? environment, String? workingDirectory, bool background = false}) async {
    if (isYtDlp(executable)) arguments = [...ytDlpIsolation, ...familyArguments, ...arguments];
    if (IosPython.runs(executable)) {
      return IosPython.current!.start(executable, arguments, environment);
    }
    // Its own HTTPS follows 证书来源 and 抗量子加密 (lib/yt_dlp_tls.dart).
    if (isYtDlp(executable)) {
      arguments = YtDlpTls.withPlugin(arguments, ytDlpIsolation.length);
      environment = {...YtDlpTls.environment, ...?environment};
      // On computers the core's QuickJS solves YouTube's challenges; Deno,
      // still passed with --js-runtimes, takes over where it cannot.
      if (JsChallengePlugin.desktop case (final folder, final core)) {
        arguments = [
          ...arguments.take(ytDlpIsolation.length),
          '--plugin-dirs',
          folder,
          ...arguments.skip(ytDlpIsolation.length)
        ];
        environment = {...environment, 'LUMTUB_CORE': core};
      }
    }
    (arguments, environment) = NetworkProxy.hideCredentials(arguments, environment);
    if (AndroidPython.runs(executable)) {
      (executable, arguments, environment) =
          AndroidPython.current!.command(executable, arguments, environment);
    }
    final process = await Process.start(executable, arguments,
        environment: environment, workingDirectory: workingDirectory);
    final tree = adopt(process);
    if (background && tree is ProcessTree) NativeCore.instance?._background(tree._job, process.pid);
    return tree;
  }

  /// What every yt-dlp run starts with: no configuration file and no plugin
  /// folder of the computer's or the user's own, so a yt-dlp configuration
  /// or plugin left on the computer cannot change what Lumtub runs.
  static const ytDlpIsolation = ['--ignore-config', '--no-plugin-dirs'];

  /// Whether every yt-dlp run connects over IPv4 only (网络 › 只用 IPv4).
  static bool forceIpv4 = false;

  /// The address family ('4' or '6') yt-dlp keeps to for a while after
  /// YouTube took the other one for a bot: it rates IPv4 addresses and
  /// IPv6 /64 networks apart, so one is often let through when the other
  /// is not.
  static String? _family;
  static DateTime _familyUntil = DateTime(0);

  /// Keeps yt-dlp to IPv[family] for [period]; null goes back to the setting.
  static void switchFamily(String? family, [Duration period = const Duration(minutes: 30)]) {
    _family = family;
    _familyUntil = family == null ? DateTime(0) : DateTime.now().add(period);
  }

  /// The family a bot check switched to, while it holds.
  static String? get switchedFamily =>
      _family != null && DateTime.now().isBefore(_familyUntil) ? _family : null;

  /// What each yt-dlp run is told about the address family.
  static List<String> get familyArguments => switch (switchedFamily) {
        '6' => const ['--force-ipv6'],
        '4' => const ['--force-ipv4'],
        _ => forceIpv4 ? const ['--force-ipv4'] : const [],
      };

  /// Whether [executable] is a yt-dlp, by its file name.
  static bool isYtDlp(String executable) {
    var name = executable.split(RegExp(r'[/\\]')).last.toLowerCase();
    if (name.endsWith('.exe')) name = name.substring(0, name.length - 4);
    return name == 'yt-dlp' || name == 'yt-dlp-bundled';
  }

  /// [process] in a tree of its own, or [process] itself where there is
  /// none (without the DLL, or off Windows).
  static Process adopt(Process process) {
    final core = NativeCore.instance;
    if (core == null) return process;
    final job = core._adopt(process.pid);
    return job == 0 ? process : ProcessTree._(process, job);
  }

  final Process _process;
  int _job;

  void _release() {
    final job = _job;
    if (job == 0) return;
    _job = 0;
    NativeCore.instance?._close(job);
  }

  @override
  bool kill([ProcessSignal signal = ProcessSignal.sigterm]) {
    final job = _job;
    if (job != 0 && NativeCore.instance!._kill(job, 1)) return true;
    return _process.kill(signal);
  }

  @override
  int get pid => _process.pid;
  @override
  Future<int> get exitCode => _process.exitCode;
  @override
  Stream<List<int>> get stdout => _process.stdout;
  @override
  Stream<List<int>> get stderr => _process.stderr;
  @override
  IOSink get stdin => _process.stdin;
}

/// The key exchange one host's TLS last agreed on.
class TlsSeen {
  const TlsSeen(
      {required this.host, required this.group, required this.postQuantum, required this.at});

  factory TlsSeen.fromJson(Map<Object?, Object?> json) => TlsSeen(
        host: json['host']?.toString() ?? '',
        group: json['group']?.toString() ?? '',
        postQuantum: json['quantum'] == true,
        at: DateTime.fromMillisecondsSinceEpoch(((json['at'] as num?)?.toInt() ?? 0) * 1000),
      );

  final String host;

  /// X25519MLKEM768, X25519, P-256… or TLS 1.2, which has no post-quantum exchange.
  final String group;
  final bool postQuantum;
  final DateTime at;
}

/// The tests of [NativeCore.messageIs], in the core's numbering.
enum MessageTest {
  /// About a subtitle request.
  subtitle,

  /// libmpv's "Failed to open" with nothing else.
  bareOpen,

  /// An HTTP status with no address that says which request failed.
  unattributedHttp,
}
