import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/learning/ed25519.dart';
import 'package:lumtub/learning/license.dart';

List<int> _hex(String s) =>
    [for (var i = 0; i < s.length; i += 2) int.parse(s.substring(i, i + 2), radix: 16)];

const _testKey = [
  3,
  161,
  7,
  191,
  243,
  206,
  16,
  190,
  29,
  112,
  221,
  24,
  231,
  75,
  192,
  153,
  103,
  228,
  214,
  48,
  155,
  165,
  13,
  95,
  29,
  220,
  134,
  100,
  18,
  85,
  49,
  184
];
const _good =
    'LT1.eyJuIjoiSmF5IEV4YW1wbGUiLCJwIjoibGVhcm4iLCJkIjoiMjAyNi0xMS0yMCJ9.K_ZBIyNpn-gFlz4yVnU7WQfOU_93o9OFgLIBUXceMwGY92TqVAAuHesfCRUjM_XOoUEqPA2hh_-7f2x4wc_kBQ';
const _otherProduct =
    'LT1.eyJuIjoiSmF5IiwicCI6Im90aGVyIiwiZCI6IjIwMjYtMTEtMjAifQ.YO1lbd-051i6oiTkncF_3HkHMyK5Y1wyV3MhSv9i4CIBQsancuCal9_gzu1p-u_aBlZVCP1ArpdE8sJqZdVmBw';

void main() {
  test('RFC 8032 test vectors verify', () {
    expect(
      ed25519Verify(
        publicKey: _hex('d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a'),
        message: const [],
        signature: _hex(
            'e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b'),
      ),
      isTrue,
    );
    final key = _hex('3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c');
    final sig = _hex(
        '92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00');
    expect(ed25519Verify(publicKey: key, message: const [0x72], signature: sig), isTrue);
    expect(ed25519Verify(publicKey: key, message: const [0x73], signature: sig), isFalse);
    expect(
        ed25519Verify(
            publicKey: key, message: const [0x72], signature: [...sig.sublist(0, 63), sig[63] ^ 1]),
        isFalse);
  });

  test('a license signed by the key is read, with line breaks a chat app adds', () {
    final license = LearningLicense.parse('  ${_good.substring(0, 40)}\n${_good.substring(40)} ',
        key: _testKey);
    expect(license, isNotNull);
    expect(license!.name, 'Jay Example');
    expect(license.issued, '2026-11-20');
  });

  test('changed, foreign or other-product codes are refused', () {
    expect(LearningLicense.parse(_good.replaceFirst('SmF5', 'SmF6'), key: _testKey), isNull);
    expect(LearningLicense.parse(_good), isNull);
    expect(LearningLicense.parse(_otherProduct, key: _testKey), isNull);
    expect(LearningLicense.parse('hello', key: _testKey), isNull);
    expect(LearningLicense.parse('LT1.!!!.???', key: _testKey), isNull);
  });

  test('an Ed25519 activation receipt counts only for its code and device, when kept', () {
    const key = [
      20,
      8,
      140,
      165,
      60,
      26,
      206,
      148,
      234,
      252,
      228,
      161,
      119,
      136,
      152,
      186,
      144,
      179,
      30,
      117,
      254,
      110,
      148,
      214,
      83,
      62,
      77,
      48,
      233,
      223,
      170,
      60
    ];
    const receipt =
        'LA1.eyJjIjoiMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWYiLCJ2IjoiZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTAiLCJ0IjoiMjAyNi0xMS0yMSJ9.VHJam8_1fGVgC_dDkL-3TiCYf8C17rdDd9R8mVG0-5cwNRo7yFmNdiWQfErXpUSecmdRY6l4ZWkf_R7Ij1KZBw';
    const code = '0123456789abcdef0123456789abcdef';
    const device = 'fedcba9876543210fedcba9876543210';
    // An Ed25519 receipt counts only as one kept from an older version.
    expect(ActivationReceipt.verify(receipt, codeId: code, device: device, key: key), isNull);
    expect(
        ActivationReceipt.verify(receipt, codeId: code, device: device, key: key, kept: true)?.day,
        DateTime(2026, 11, 21));
    expect(
        ActivationReceipt.verify(receipt,
            codeId: code, device: '0' * 32, key: key, kept: true),
        isNull);
    expect(
        ActivationReceipt.verify(receipt,
            codeId: '1' * 32, device: device, key: key, kept: true),
        isNull);
    expect(ActivationReceipt.verify(receipt, codeId: code, device: device, kept: true), isNull);
    expect(
        ActivationReceipt.verify(receipt.replaceFirst('LA1.e', 'LA1.f'),
            codeId: code, device: device, key: key, kept: true),
        isNull);
  });

  group('Ed448 codes and receipts', () {
    const key448 = [
      132, 107, 125, 201, 251, 230, 155, 78, 168, 111, 215, 244, 51, 201, 7, 128, 24, 140, 174, //
      235, 80, 135, 21, 89, 123, 183, 228, 203, 59, 117, 151, 109, 35, 164, 254, 192, 227, 73,
      142, 178, 116, 189, 182, 85, 125, 84, 123, 78, 139, 203, 74, 208, 207, 41, 162, 188, 128,
    ];
    // Signed with `openssl pkeyutl -rawin` and a test key.
    const code =
        'LT2.eyJuIjoiSmF5IEV4YW1wbGUiLCJwIjoibGVhcm4iLCJkIjoiMjAyNi0xMi0wNSIsIm0iOjV9.8A5AGKrNf-a23rxT4PrRUJsIg_B-Zh34hXykzmcwV0Rvz2VyMfrQGUZPdcG_R07IDY1AP58JRPAAEN4ebWl8hH8ejAIChZ8SdYjlvNdMjuzP3vLvWcdkl7IBB_v-TZMWC6pHT6W91dTPsvCrJGWi2RoA';
    const otherProduct =
        'LT2.eyJuIjoiSmF5IiwicCI6Im90aGVyIiwiZCI6IjIwMjYtMTItMDUifQ.FNsQIA3WHW73PDHL7Rvd9t00wvmmGEUWlHWs5cP0ju4rw7YQhUOBYbZUOWIzLqyvejYAYV_7rNUAp4zyyU6tP2Cqy2rfw3N6EvTvaTK30A7BbJKjcGksUEvDL9j5VjWT97ks8r1RmTkXtuCTMAIUSwUA';
    const receipt =
        'LA2.eyJjIjoiMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWYiLCJ2IjoiZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTAiLCJ0IjoiMjAyNi0xMi0wNSJ9.dRqMoFeZ3RksczSQkRump6Bgk0zSkC1ZkgZBbnXNNlNznI-ri-BwnHUGYJbIFvJsfRvflhkOWVKA8S1jOfp_hbb7WPGgOElDOSUSYzqksiMaeKglHzH49eWiytXNI0PGoxxEcN1gvHSOfbyNZkLI7x0A';
    // The same receipt signed under the license context.
    const crossed =
        'LA2.eyJjIjoiMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWYiLCJ2IjoiZmVkY2JhOTg3NjU0MzIxMGZlZGNiYTk4NzY1NDMyMTAiLCJ0IjoiMjAyNi0xMi0wNSJ9.dH9Ck3mU9CyYu1bcfBWcN9AhMh33HaJWxK2zWXyHn_zM12VqXITjRrsoaLqAjIloO7928jddfeSABrQFKrcpoi9xazdoNy2cpYzs6HVbL8Su6Gx_rM_pOsohx9d3BWQJ8xjTozB72s4zSYqL3tzB5ykA';
    const id = '0123456789abcdef0123456789abcdef';
    const device = 'fedcba9876543210fedcba9876543210';

    test('an LT2 code signed by the Ed448 key is read', () {
      final license = LearningLicense.parse(' ${code.substring(0, 50)}\n${code.substring(50)}',
          key448: key448);
      expect(license?.name, 'Jay Example');
      expect(license?.issued, '2026-12-05');
      expect(LearningLicense.parse(code), isNull, reason: 'another key');
      expect(LearningLicense.parse(code.replaceFirst('SmF5', 'SmF6'), key448: key448), isNull);
      expect(LearningLicense.parse(otherProduct, key448: key448), isNull);
      // An LT2 code with an Ed25519 signature, or the other way round.
      expect(LearningLicense.parse(_good.replaceFirst('LT1.', 'LT2.'), key: _testKey), isNull);
      expect(LearningLicense.parse(code.replaceFirst('LT2.', 'LT1.'), key448: key448), isNull);
    });

    test('an LA2 receipt counts only for its code and device', () {
      expect(
          ActivationReceipt.verify(receipt, codeId: id, device: device, key448: key448)?.day,
          DateTime(2026, 12, 5));
      expect(ActivationReceipt.verify(receipt, codeId: id, device: '0' * 32, key448: key448),
          isNull);
      expect(ActivationReceipt.verify(receipt, codeId: id, device: device), isNull);
      expect(ActivationReceipt.verify(crossed, codeId: id, device: device, key448: key448), isNull);
    });
  });

  test('a code id is the start of its SHA-256', () {
    final license = LearningLicense.parse(_good, key: _testKey)!;
    expect(license.id, hasLength(32));
    expect(license.id, matches(RegExp(r'^[0-9a-f]{32}$')));
  });
}
