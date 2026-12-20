import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/cast/airplay.dart';
import 'package:lumtub/cast/airplay_audio.dart';
import 'package:lumtub/cast/cast_device.dart';
import 'package:lumtub/cast/mdns.dart';
import 'package:lumtub/native_core.dart';

MdnsService _service(Map<String, String> txt) => MdnsService(
    id: 'Living Room._airplay._tcp.local',
    name: 'Living Room',
    host: InternetAddress('192.168.1.30'),
    port: 7000,
    txt: txt);

void main() {
  test('reads the feature bits', () {
    expect(airPlayFeatures('0x5A7FFFF7,0x1E'), 0x1E5A7FFFF7);
    expect(airPlayFeatures('0x77'), 0x77);
    expect(airPlayFeatures(null), 0);
    expect(airPlayFeatures('junk'), 0);
  });

  test('tells AirPlay 2 receivers, PINs and speakers apart', () {
    final tv = AirPlayDevice.fromService(
        _service({
          'features': '0x4A7FDFD5,0xBC177FDE',
          'flags': '0x244',
          'deviceid': 'AA:BB:CC:DD:EE:FF',
          'model': 'AppleTV11,1'
        }),
        null)!;
    expect(tv.id, 'airplay:AA:BB:CC:DD:EE:FF');
    expect(tv.name, 'Living Room');
    expect(tv.protocol, CastProtocol.airplay);
    expect(tv.v2, isTrue);
    expect(tv.needsPin, isTrue);
    final old = AirPlayDevice.fromService(_service({'features': '0x5A7FFFF7', 'sf': '0x4'}), null)!;
    expect(old.v2, isFalse);
    expect(old.needsPin, isFalse);
    expect(tv.audioOnly, isFalse);
    // A HomePod and a Mac take sound, which the core sends them.
    final homePod = AirPlayDevice.fromService(
        _service({'features': '0x4A7FCA00,0xBC354BD0', 'model': 'AudioAccessory5,1'}), null)!;
    expect(homePod.audioOnly, isTrue);
    expect(homePod.streamsAudio, isTrue);
    final mac = AirPlayDevice.fromService(
        _service({'features': '0x4A7FDFD5,0xBC177FDE', 'model': 'Mac14,2'}), null)!;
    expect(mac.audioOnly, isTrue);
    // A first-generation AirPlay speaker (audio, no AirPlay 2 pairing) is
    // left out, as is a receiver with neither picture nor sound.
    expect(AirPlayDevice.fromService(_service({'features': '0x200'}), null), isNull);
    expect(AirPlayDevice.fromService(_service({'features': '0x0,0x10000'}), null), isNull);
  });

  test('tells which receivers the core can send sound to', () {
    expect(airPlayStreamsAudio(1 << 9 | 1 << 48), isTrue);
    expect(airPlayStreamsAudio(1 << 40 | 1 << 38), isTrue, reason: 'buffered audio');
    expect(airPlayStreamsAudio(1 << 9 | 1 << 46), isTrue);
    expect(airPlayStreamsAudio(1 << 9), isFalse, reason: 'no AirPlay 2 pairing');
    expect(airPlayStreamsAudio(1 << 48), isFalse, reason: 'no audio');
  });

  test('reads AirPlay 2 speakers announced as RAOP', () {
    MdnsService raop(String name, Map<String, String> txt) => MdnsService(
        id: '$name._raop._tcp.local',
        name: name,
        host: InternetAddress('192.168.1.40'),
        port: 7000,
        txt: txt);
    final speaker = AirPlayDevice.fromRaop(
        raop('a0b1C2D3E4F5@Kitchen', {'ft': '0x4A7FCA00,0xBC354BD0', 'sf': '0x4', 'am': 'X'}),
        null)!;
    expect(speaker.id, 'airplay:A0:B1:C2:D3:E4:F5');
    expect(speaker.name, 'Kitchen');
    expect(speaker.audioOnly, isTrue);
    expect(speaker.needsPin, isFalse);
    expect(speaker.port, 7000);
    expect(AirPlayDevice.fromRaop(raop('A0B1C2D3E4F5@Old', {'ft': '0x200'}), null), isNull);
    expect(AirPlayDevice.fromRaop(raop('Kitchen', {'ft': '0x4A7FCA00,0xBC354BD0'}), null), isNull);
    expect(raopService, '_raop._tcp.local');
  });

  test('a group of speakers is one audio-only device', () {
    AirPlayDevice speaker(String id, String name) => AirPlayDevice(
        id: id,
        name: name,
        address: InternetAddress('192.168.1.50'),
        port: 7000,
        features: 1 << 9 | 1 << 48,
        audioOnly: true);
    final group = AirPlaySpeakers([speaker('a', 'Kitchen'), speaker('b', 'Bedroom')]);
    expect(group.name, 'Kitchen, Bedroom');
    expect(group.id, 'airplay-speakers:a,b');
    expect(group.audioOnly, isTrue);
    expect(group.protocol, CastProtocol.airplay);
    expect(group.host, '192.168.1.50');
    expect(airPlayReceiverAsk(speaker('a', 'Kitchen'), volume: 0.5), {
      'id': 'a',
      'name': 'Kitchen',
      'address': '192.168.1.50:7000',
      'volume': 0.5,
      'features': 1 << 9 | 1 << 48,
    });
    final homePod = AirPlayDevice(
        id: 'c',
        name: 'HomePod',
        address: InternetAddress('fe80::1'),
        port: 7000,
        features: 1 << 40 | 1 << 41 | 1 << 48,
        audioOnly: true);
    final ask = airPlayReceiverAsk(homePod, credentials: 'k');
    expect(ask['address'], '[fe80::1]:7000');
    expect(ask['credentials'], 'k');
    expect(ask['features'], 1 << 40 | 1 << 41 | 1 << 48);
    expect(airPlayAudioState({'state': 'playing', 'error': null}), CastState.playing);
    expect(airPlayAudioState({'state': 'paused'}), CastState.paused);
    expect(airPlayAudioState({'state': 'loading'}), CastState.loading);
    expect(airPlayAudioState({'state': 'ended'}), CastState.stopped);
    expect(airPlayAudioState({'state': 'playing', 'error': 'every speaker stopped'}),
        CastState.stopped);
  });

  test('the core refuses speakers it cannot reach', () async {
    await expectLater(
        airPlayAudioAsk('start', ask: {
          'receivers': [
            {'id': 'x', 'name': 'X', 'address': '127.0.0.1:1', 'features': 1 << 40 | 1 << 41}
          ],
          'url': 'http://127.0.0.1:1/x.m4a',
        }),
        throwsA(isA<CastException>()
            .having((e) => e.message, 'message', contains('could not reach the speaker'))));
    await expectLater(airPlayAudioAsk('status', session: 987654),
        throwsA(isA<CastException>().having((e) => e.message, 'message', 'no such session')));
    await expectLater(airPlayAudioAsk('pause', session: 987654), throwsA(isA<CastException>()));
  }, skip: NativeCore.instance == null ? 'needs LUMTUB_CORE_DLL' : null);

  test('asks the LAN for AirPlay', () {
    final q = mdnsQuery(airPlayService);
    expect(q.sublist(q.length - 5), [0, 0, 12, 0, 1]);
    expect(String.fromCharCodes(q.sublist(13, 21)), '_airplay');
  });

  // Run against a receiver given in LUMTUB_AIRPLAY_FAKE (PIN 1111), with
  // the core library in LUMTUB_CORE_DLL.
  final fake = Platform.environment['LUMTUB_AIRPLAY_FAKE'];
  test('pairs, plays and steers a receiver', () async {
    final parts = fake!.split(':');
    final pairings = AirPlayPairings();
    final device = AirPlayDevice(
        id: 'fake',
        name: 'Fake',
        address: InternetAddress(parts[0]),
        port: int.parse(parts[1]),
        features: 1 | 1 << 48,
        flags: 0x8,
        pairings: pairings);
    const media =
        CastMedia(url: 'http://127.0.0.1:1/x.m3u8', title: 'x', start: Duration(seconds: 5));
    await expectLater(device.load(media), throwsA(isA<AirPlayPinNeeded>()));
    var pairing = await device.startPairing();
    await expectLater(device.finishPairing(pairing, '0000'), throwsA(isA<CastException>()));
    pairing = await device.startPairing();
    await device.finishPairing(pairing, '1111');
    expect(await pairings.of('fake'), isNotNull);
    await device.load(media);
    expect((await device.status())!.state, CastState.playing);
    await device.pause();
    await device.seek(const Duration(seconds: 42));
    final status = (await device.status())!;
    expect(status.state, CastState.paused);
    expect(status.position, const Duration(seconds: 42));
    expect(status.duration, const Duration(seconds: 100));
    await device.stop();
    expect(await device.status(), isNull);
  }, skip: fake == null);
}
