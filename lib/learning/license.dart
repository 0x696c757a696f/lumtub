import 'dart:convert';

import 'package:crypto/crypto.dart';

import '../native_core.dart';
import 'ed25519.dart';

/// Whether the Ed448 [signature] holds for [message] under [key], checked
/// by the core; false without it.
bool _ed448(List<int> key, List<int> message, List<int> signature) =>
    NativeCore.ed448Verify(key, message, signature) ?? false;

/// A learning pack license: who it was made for and when, signed with
/// the author's key. It is checked here, offline; nothing is sent
/// anywhere. Lumtub is open source, so the check can be taken out of a
/// build; it is kept plain on purpose, for the people who pay.
class LearningLicense {
  const LearningLicense({required this.name, required this.issued, required this.code});

  /// The buyer's name as they gave it, shown in the settings.
  final String name;
  final String issued;

  /// The code as it was entered, kept to check again at the next start.
  final String code;

  /// The code's id: how the license server keeps its devices and how a
  /// code is named in its list of revoked ones.
  String get id => sha256.convert(utf8.encode(code)).toString().substring(0, 32);

  /// Codes made before December 2026: Ed25519, still taken so the codes
  /// people have keep working.
  static const _prefix = 'LT1.';
  static const _context = 'lumtub-license-v1\n';

  /// Codes made since: Ed448, as 256-bit curves are no longer trusted
  /// alone.
  static const _prefix2 = 'LT2.';
  static const _context2 = 'lumtub-license-v2\n';

  /// The author's Ed25519 public key, for LT1 codes.
  static const publicKey = [
    92, 203, 159, 16, 74, 151, 175, 115, 174, 26, 30, 150, 154, 75, 64, 178, //
    245, 5, 87, 31, 181, 23, 50, 133, 133, 226, 91, 128, 111, 232, 16, 148,
  ];

  /// The author's Ed448 public key, for LT2 codes, activation receipts and
  /// the dictionary sums. The license server derives its private half from
  /// the Ed25519 one (HKDF-SHA-512).
  static const publicKey448 = [
    123, 185, 71, 88, 26, 230, 27, 94, 139, 36, 25, 242, 13, 10, 64, 1, 245, 47, 92, //
    142, 107, 43, 150, 111, 246, 58, 249, 59, 102, 90, 94, 188, 251, 165, 72, 241, 128, 56,
    121, 64, 66, 6, 4, 5, 73, 72, 233, 77, 8, 110, 217, 74, 175, 26, 191, 72, 128,
  ];

  /// The license in [text], or null when it is not one signed by [key]
  /// (LT1) or [key448] (LT2). Spaces and line breaks a message app adds
  /// are ignored.
  static LearningLicense? parse(String text,
      {List<int> key = publicKey, List<int> key448 = publicKey448}) {
    final code = text.replaceAll(RegExp(r'\s'), '');
    final newer = code.startsWith(_prefix2);
    if (!newer && !code.startsWith(_prefix)) return null;
    final parts = code.substring(_prefix.length).split('.');
    if (parts.length != 2) return null;
    try {
      final payload = base64Url.decode(base64Url.normalize(parts[0]));
      final signature = base64Url.decode(base64Url.normalize(parts[1]));
      final holds = newer
          ? _ed448(key448, [...utf8.encode(_context2), ...payload], signature)
          : ed25519Verify(
              publicKey: key,
              message: [...utf8.encode(_context), ...payload],
              signature: signature);
      if (!holds) return null;
      final fields = jsonDecode(utf8.decode(payload));
      if (fields is! Map || fields['p'] != 'learn') return null;
      return LearningLicense(
          name: '${fields['n'] ?? ''}'.trim(), issued: '${fields['d'] ?? ''}', code: code);
    } on FormatException {
      return null;
    }
  }
}

/// The learning pack's SHA256SUMS, signed by the workflow that publishes
/// the dictionaries with the same Ed448 key as licenses (under its own
/// context, so a signature for one is never one for the other), in
/// [signatureName]. A dictionary is used only when its sum is in a list
/// signed so: a file swapped on the download server, or the list beside
/// it, is refused. The Ed25519 `SHA256SUMS.sig` beside it is for older
/// versions.
class SignedSums {
  SignedSums._(this.text);

  final String text;

  static const signatureName = 'SHA256SUMS.ed448.sig';
  static const _context = 'lumtub-learning-sums-v2\n';

  /// [sums] when [signature] (base64) signs it, else null.
  static SignedSums? verify(List<int> sums, String signature,
      {List<int> key = LearningLicense.publicKey448}) {
    try {
      final bytes = base64.decode(signature.trim());
      if (!_ed448(key, [...utf8.encode(_context), ...sums], bytes)) return null;
      return SignedSums._(utf8.decode(sums));
    } on FormatException {
      return null;
    }
  }

  /// The SHA-256 sum listed for [name], or null.
  String? of(String name) =>
      RegExp('^([0-9a-f]{64}) [ *]?${RegExp.escape(name)}\\s*\$', multiLine: true)
          .firstMatch(text)
          ?.group(1);
}

/// The license server's word that a code is active on one device: the
/// code's id, the device and the day, signed with the license key under
/// its own context. Kept beside the code, it lets the pack work offline
/// on that device; copied to another, it does not match.
class ActivationReceipt {
  const ActivationReceipt._(this.day);

  /// The day the server last confirmed it.
  final DateTime day;

  /// Ed25519 receipts, kept by versions before December 2026.
  static const _prefix = 'LA1.';
  static const _context = 'lumtub-activation-v1\n';

  /// Ed448 receipts, which the server gives now (as `receipt2`).
  static const _prefix2 = 'LA2.';
  static const _context2 = 'lumtub-activation-v2\n';

  /// The receipt in [text] when it is signed and for [codeId] on
  /// [device], else null. An older Ed25519 receipt counts only when
  /// [kept]: one saved by an earlier version, until the next check-in
  /// replaces it; a receipt just received must be Ed448.
  static ActivationReceipt? verify(String text,
      {required String codeId,
      required String device,
      bool kept = false,
      List<int> key = LearningLicense.publicKey,
      List<int> key448 = LearningLicense.publicKey448}) {
    final newer = text.startsWith(_prefix2);
    if (!newer && !(kept && text.startsWith(_prefix))) return null;
    final parts = text.substring(_prefix.length).split('.');
    if (parts.length != 2) return null;
    try {
      final payload = base64Url.decode(base64Url.normalize(parts[0]));
      final signature = base64Url.decode(base64Url.normalize(parts[1]));
      final holds = newer
          ? _ed448(key448, [...utf8.encode(_context2), ...payload], signature)
          : ed25519Verify(
              publicKey: key,
              message: [...utf8.encode(_context), ...payload],
              signature: signature);
      if (!holds) return null;
      final fields = jsonDecode(utf8.decode(payload));
      if (fields is! Map || fields['c'] != codeId || fields['v'] != device) return null;
      final day = DateTime.tryParse('${fields['t']}');
      return day == null ? null : ActivationReceipt._(day);
    } on FormatException {
      return null;
    }
  }
}
