import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/app_preferences.dart';
import 'package:lumtub/cast/cast_controller.dart';
import 'package:lumtub/cast/cast_device.dart';
import 'package:lumtub/cast/cast_net.dart';
import 'package:lumtub/cast/cast_stream.dart';
import 'package:lumtub/cast/chromecast.dart';
import 'package:lumtub/cast/dlna.dart';
import 'package:lumtub/cast/mdns.dart';
import 'package:lumtub/invidious_streams.dart';
import 'package:lumtub/piped_streams.dart';
import 'package:lumtub/player_settings.dart';
import 'package:lumtub/video_codec.dart';

const _description = '''<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0"><specVersion><major>1</major><minor>0</minor></specVersion>
<URLBase>http://192.168.1.20:8080/</URLBase>
<device><deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
<friendlyName>Living Room &amp; TV</friendlyName><UDN>uuid:1234-abcd</UDN>
<serviceList>
<service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><controlURL>/rc/control</controlURL></service>
<service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><serviceId>urn:upnp-org:serviceId:AVTransport</serviceId><controlURL>/upnp/control/AVTransport</controlURL></service>
</serviceList></device></root>''';

Uint8List _mdnsPacket({List<int> address = const [192, 168, 1, 77]}) {
  final out = BytesBuilder();
  out.add([0, 0, 0x84, 0, 0, 0, 0, 4, 0, 0, 0, 0]);
  final ptrName = <int>[];
  for (final label in ['_googlecast', '_tcp', 'local']) {
    ptrName
      ..add(label.length)
      ..addAll(utf8.encode(label));
  }
  ptrName.add(0);
  // Record 1: name at offset 12.
  out.add(ptrName);
  out.add([0, 12, 0x00, 1, 0, 0, 0, 120]);
  final ptrData = [14, ...utf8.encode('Chromecast-abc'), 0xC0, 12];
  out.add([0, ptrData.length]);
  out.add(ptrData);
  // Record 2: SRV for the instance name (written out in full).
  final srvName = BytesBuilder()
    ..addByte(14)
    ..add(utf8.encode('Chromecast-abc'))
    ..add([0xC0, 12]);
  out.add(srvName.toBytes());
  final target = [6, ...utf8.encode('abc123'), 5, ...utf8.encode('local'), 0];
  out.add([0, 33, 0x80, 1, 0, 0, 0, 120, 0, 6 + target.length, 0, 0, 0, 0, 0x1F, 0x49]);
  out.add(target);
  // Record 3: TXT.
  out.add(srvName.toBytes());
  final txt = <int>[];
  for (final entry in ['id=0f1e2d', 'fn=Bedroom TV', 'md=Chromecast']) {
    txt
      ..add(entry.length)
      ..addAll(utf8.encode(entry));
  }
  out.add([0, 16, 0x80, 1, 0, 0, 0, 120, 0, txt.length]);
  out.add(txt);
  // Record 4: A record for the target.
  out.add(target);
  out.add([0, 1, 0x80, 1, 0, 0, 0, 120, 0, 4, ...address]);
  return out.toBytes();
}

class _FakeCastDevice implements CastDevice {
  @override
  String get id => 'fake';
  @override
  String get name => 'Fake';
  @override
  CastProtocol get protocol => CastProtocol.dlna;
  @override
  String get host => '192.168.1.20';
  @override
  int get port => 8080;
  @override
  bool get audioOnly => false;
  final calls = <String>[];
  CastStatus? next;
  @override
  Future<void> load(CastMedia media) async => calls.add('load ${media.url}');
  @override
  Future<void> play() async => calls.add('play');
  @override
  Future<void> pause() async => calls.add('pause');
  @override
  Future<void> seek(Duration position) async => calls.add('seek ${position.inSeconds}');
  @override
  Future<void> stop() async => calls.add('stop');
  @override
  Future<CastStatus?> status() async => next;
  @override
  Future<void> close() async => calls.add('close');
}

class _SlowCastDevice extends _FakeCastDevice {
  final loaded = Completer<void>();
  @override
  Future<void> load(CastMedia media) async {
    calls.add('load ${media.url}');
    await loaded.future;
  }
}

void main() {
  group('DLNA parsing', () {
    test('reads an SSDP reply', () {
      final found = parseSsdpResponse(
          'HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: http://192.168.1.20:8080/desc.xml\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\nUSN: uuid:1234::urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n');
      expect(found?.location.toString(), 'http://192.168.1.20:8080/desc.xml');
      expect(found?.st, contains('MediaRenderer'));
      expect(found?.usn, startsWith('uuid:1234'));
      expect(parseSsdpResponse('HTTP/1.1 500 Error\r\n\r\n'), isNull);
      expect(parseSsdpResponse('HTTP/1.1 200 OK\r\nST: x\r\n\r\n'), isNull);
      expect(
          ssdpSearchRequest(),
          allOf(contains('M-SEARCH * HTTP/1.1'), contains('ST: $mediaRendererType'),
              endsWith('\r\n\r\n')));
    });

    test('asks a device only at the address it answered from', () {
      final from = InternetAddress('192.168.1.20');
      expect(sameAddress('192.168.1.20', from), isTrue);
      expect(sameAddress('127.0.0.1', from), isFalse);
      expect(sameAddress('192.168.1.1', from), isFalse);
      expect(sameAddress('tv.local', from), isFalse);
      expect(sameAddress('[fe80::1]', InternetAddress('fe80::1')), isTrue);
    });

    test('reads a device reply only up to its limit', () async {
      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      addTearDown(() => server.close(force: true));
      server.listen((request) {
        final size = int.parse(request.uri.queryParameters['size']!);
        request.response.write('x' * size);
        unawaited(request.response.close());
      });
      final client = HttpClient();
      addTearDown(() => client.close(force: true));
      Future<String> read(int size) async {
        final request =
            await client.getUrl(Uri.parse('http://127.0.0.1:${server.port}/?size=$size'));
        return readDeviceReply(await request.close(), limit: 1000);
      }

      expect(await read(1000), hasLength(1000));
      await expectLater(read(1001), throwsA(isA<HttpException>()));
    });

    test('reads a device description', () {
      final d =
          parseDeviceDescription(_description, Uri.parse('http://192.168.1.20:8080/desc.xml'));
      expect(d.name, 'Living Room & TV');
      expect(d.udn, 'uuid:1234-abcd');
      expect(d.services, hasLength(2));
      expect(d.avTransport?.type, 'urn:schemas-upnp-org:service:AVTransport:1');
      expect(d.avTransport?.controlUrl.toString(),
          'http://192.168.1.20:8080/upnp/control/AVTransport');
      // Without URLBase the description's own address is the base.
      final relative = parseDeviceDescription(
          _description.replaceAll(RegExp(r'<URLBase>.*</URLBase>'), ''),
          Uri.parse('http://10.0.0.5:49152/dev/desc.xml'));
      expect(relative.avTransport?.controlUrl.toString(),
          'http://10.0.0.5:49152/upnp/control/AVTransport');
      // Lebo (乐播) receivers give a bare "_urn:…" path.
      final lebo = parseDeviceDescription(
          _description.replaceAll(RegExp(r'<URLBase>.*</URLBase>'), '').replaceAll(
              '/upnp/control/AVTransport', '_urn:schemas-upnp-org:service:AVTransport_control'),
          Uri.parse('http://10.0.0.6:49152/description.xml'));
      expect(lebo.avTransport?.controlUrl.toString(),
          'http://10.0.0.6:49152/_urn:schemas-upnp-org:service:AVTransport_control');
    });

    test('keeps the cast format chosen for each device', () {
      final saved = AppPreferences.fromJson(jsonDecode(jsonEncode(
              const AppPreferences(castFormats: {'uuid:tv': 'mp4', 'uuid:phone': 'hls'}).toJson()))
          as Map<String, dynamic>);
      expect(saved.castFormats, {'uuid:tv': 'mp4', 'uuid:phone': 'hls'});
      expect(
          AppPreferences.fromJson({
            'castFormats': {'a': 'webm', 'b': 'ts', 'c': 'mkv'}
          }).castFormats,
          {'b': 'ts', 'c': 'mkv'});
    });

    test('tells renderers on Apple devices from TVs', () {
      expect(
          parseDeviceDescription(_description, Uri.parse('http://192.168.1.20:8080/desc.xml'))
              .apple,
          isFalse);
      expect(looksApple('iPhone - Nero Receiver'), isTrue);
      expect(looksApple('电视助手: iPhone'), isTrue);
      expect(looksApple('Living room Mac mini'), isTrue);
      expect(looksApple('Bedroom (tvOS 18) Infuse'), isTrue);
      expect(looksApple('Samsung QN90 Smart TV'), isFalse);
      expect(looksApple('Machine room TV'), isFalse);
    });

    test('builds a SOAP envelope with escaped arguments', () {
      final body = soapEnvelope('urn:schemas-upnp-org:service:AVTransport:1', 'SetAVTransportURI',
          {'InstanceID': '0', 'CurrentURI': 'http://x/v?a=1&b=2'});
      expect(body,
          contains('<u:SetAVTransportURI xmlns:u="urn:schemas-upnp-org:service:AVTransport:1">'));
      expect(body, contains('<InstanceID>0</InstanceID>'));
      expect(body, contains('<CurrentURI>http://x/v?a=1&amp;b=2</CurrentURI>'));
      expect(body, endsWith('</s:Envelope>'));
    });

    test('parses SOAP responses and faults', () {
      const ok =
          '<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:GetPositionInfoResponse xmlns:u="urn:schemas-upnp-org:service:AVTransport:1"><Track>1</Track><TrackDuration>0:03:25</TrackDuration><TrackMetaData>&lt;DIDL-Lite&gt;&lt;/DIDL-Lite&gt;</TrackMetaData><RelTime>0:01:02</RelTime><AbsTime/></u:GetPositionInfoResponse></s:Body></s:Envelope>';
      final map = parseSoapResponse(ok);
      expect(map['RelTime'], '0:01:02');
      expect(map['TrackDuration'], '0:03:25');
      expect(map['TrackMetaData'], '<DIDL-Lite></DIDL-Lite>');
      expect(map['AbsTime'], '');
      const fault =
          '<s:Envelope xmlns:s="x"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError><errorCode>701</errorCode><errorDescription>Transition not available</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>';
      expect(
          () => parseSoapResponse(fault),
          throwsA(isA<CastException>()
              .having((e) => e.message, 'message', 'UPnP 701: Transition not available')));
    });

    test('formats DIDL-Lite and times', () {
      final didl = didlLite(title: 'A <b> & c', url: 'http://x/v?a=1&b=2', mime: 'video/mp4');
      expect(didl, contains('<dc:title>A &lt;b&gt; &amp; c</dc:title>'));
      expect(didl, contains('http-get:*:video/mp4:'));
      expect(didl, contains('>http://x/v?a=1&amp;b=2</res>'));
      expect(formatUpnpTime(const Duration(hours: 1, minutes: 2, seconds: 3)), '1:02:03');
      expect(parseUpnpTime('00:01:23.500'),
          const Duration(minutes: 1, seconds: 23, milliseconds: 500));
      expect(parseUpnpTime('NOT_IMPLEMENTED'), isNull);
      expect(dlnaState('PAUSED_PLAYBACK'), CastState.paused);
      expect(dlnaState('NO_MEDIA_PRESENT'), CastState.stopped);
    });
  });

  test('DlnaDevice talks SOAP to a renderer', () async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    final actions = <String>[];
    final bodies = <String>[];
    server.listen((request) async {
      final action = request.headers.value('soapaction')!;
      actions.add(action);
      bodies.add(await utf8.decodeStream(request));
      final name = action.split('#').last.replaceAll('"', '');
      final out = switch (name) {
        'GetTransportInfo' => '<CurrentTransportState>PLAYING</CurrentTransportState>',
        'GetPositionInfo' => '<RelTime>0:00:42</RelTime><TrackDuration>0:10:00</TrackDuration>',
        _ => '',
      };
      request.response
        ..headers.contentType = ContentType('text', 'xml', charset: 'utf-8')
        ..write(
            '<s:Envelope xmlns:s="x"><s:Body><u:${name}Response xmlns:u="urn:schemas-upnp-org:service:AVTransport:1">$out</u:${name}Response></s:Body></s:Envelope>');
      await request.response.close();
    });
    final device = DlnaDevice(
        name: 'TV',
        id: 'uuid:1',
        serviceType: 'urn:schemas-upnp-org:service:AVTransport:1',
        controlUrl: Uri.parse('http://127.0.0.1:${server.port}/ctl'));
    await device.load(const CastMedia(url: 'http://v/x.mp4', title: 'Title'));
    expect(actions, [
      '"urn:schemas-upnp-org:service:AVTransport:1#SetAVTransportURI"',
      '"urn:schemas-upnp-org:service:AVTransport:1#Play"'
    ]);
    expect(bodies.first, contains('<CurrentURI>http://v/x.mp4</CurrentURI>'));
    expect(bodies.first, contains('&lt;dc:title&gt;Title&lt;/dc:title&gt;'));
    await device.pause();
    await device.seek(const Duration(seconds: 90));
    expect(bodies.last,
        allOf(contains('<Unit>REL_TIME</Unit>'), contains('<Target>0:01:30</Target>')));
    final status = await device.status();
    expect(status?.state, CastState.playing);
    expect(status?.position, const Duration(seconds: 42));
    expect(status?.duration, const Duration(minutes: 10));
    await device.stop();
    expect(actions.last, endsWith('#Stop"'));
  });

  group('mDNS', () {
    test('asks for the Cast service', () {
      final q = mdnsQuery(googleCastService);
      expect(q.sublist(0, 12), [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
      expect(utf8.decode(q.sublist(13, 24)), '_googlecast');
      expect(q.sublist(q.length - 5), [0, 0, 12, 0, 1]);
    });

    test('reads a reply with compressed names', () {
      final collector = MdnsCollector()..add(_mdnsPacket());
      final services = collector.services;
      expect(services, hasLength(1));
      expect(services.single.name, 'Bedroom TV');
      expect(services.single.id, '0f1e2d');
      expect(services.single.port, 8009);
      expect(services.single.host.address, '192.168.1.77');
    });

    test('takes the sender or a local-network address, and answers what the packet completed', () {
      final found = MdnsCollector().add(_mdnsPacket(), from: InternetAddress('192.168.1.77'));
      expect(found.single.host.address, '192.168.1.77');
      // Passed on by an mDNS reflector from the network next door.
      final reflected = MdnsCollector().add(_mdnsPacket(), from: InternetAddress('192.168.1.5'));
      expect(reflected.single.host.address, '192.168.1.77');
      for (final address in [
        [8, 8, 8, 8],
        [127, 0, 0, 1]
      ]) {
        final other = MdnsCollector();
        expect(other.add(_mdnsPacket(address: address), from: InternetAddress('192.168.1.5')),
            isEmpty);
        expect(other.services, isEmpty);
      }
    });

    test('ignores truncated packets', () {
      final packet = _mdnsPacket();
      final collector = MdnsCollector()..add(Uint8List.sublistView(packet, 0, packet.length - 20));
      expect(collector.services, isEmpty);
      collector.add(Uint8List.fromList([1, 2, 3]));
      expect(collector.services, isEmpty);
    });
  });

  group('speakers', () {
    MdnsService service(Map<String, String> txt) => MdnsService(
        id: 'x', name: 'Kitchen', host: InternetAddress('192.168.1.9'), port: 8009, txt: txt);

    test('a Cast device without video out is a speaker', () {
      // Chromecast Audio and Google speakers: audio out only.
      expect(chromecastAudioOnly({'ca': '4', 'md': 'Chromecast Audio'}), isTrue);
      expect(chromecastAudioOnly({'ca': '199172', 'md': 'Google Home Mini'}), isTrue);
      // A Cast group's record carries audio out and the group bit, no video.
      expect(chromecastAudioOnly({'ca': '2052', 'md': 'Google Cast Group'}), isTrue);
      // Video out (bit 0) is a screen, whatever else it does.
      expect(chromecastAudioOnly({'ca': '5', 'md': 'Chromecast'}), isFalse);
      expect(chromecastAudioOnly({'ca': '201221', 'md': 'Google Nest Hub'}), isFalse);
      // Without capabilities, a group is told by its model; anything else shows video.
      expect(chromecastAudioOnly({'md': 'Google Cast Group'}), isTrue);
      expect(chromecastAudioOnly({'md': 'Chromecast Ultra'}), isFalse);
      expect(chromecastAudioOnly({'ca': 'x'}), isFalse);
      expect(chromecastAudioOnly(const {}), isFalse);
    });

    test('the device found keeps the mark and is not dropped', () {
      expect(ChromecastDevice.fromService(service({'ca': '4'})).audioOnly, isTrue);
      expect(ChromecastDevice.fromService(service({'ca': '5'})).audioOnly, isFalse);
      expect(ChromecastDevice.fromService(service(const {})).audioOnly, isFalse);
    });

    test('a renderer that lists sound formats and no video is a speaker', () {
      expect(
          sinkIsAudioOnly(
              'http-get:*:audio/mpeg:*,http-get:*:audio/mp4:*,http-get:*:audio/x-flac:*'),
          isTrue);
      expect(sinkIsAudioOnly('http-get:*:audio/mpeg:*,http-get:*:video/mp4:*'), isFalse);
      expect(sinkIsAudioOnly(' http-get:*:Video/MP4:DLNA.ORG_PN=AVC , http-get:*:audio/mp4:*'),
          isFalse);
      // Nothing readable says nothing.
      expect(sinkIsAudioOnly(''), isFalse);
      expect(sinkIsAudioOnly(null), isFalse);
      expect(sinkIsAudioOnly('rtsp-rtp-udp:*:audio:*,junk'), isFalse);
    });

    test('the description names the ConnectionManager that lists what is played', () {
      final description = parseDeviceDescription(
          _description.replaceFirst('</serviceList>',
              '<service><serviceType>urn:schemas-upnp-org:service:ConnectionManager:1</serviceType><controlURL>/upnp/control/CM</controlURL></service></serviceList>'),
          Uri.parse('http://192.168.1.20:8080/desc.xml'));
      expect(description.connectionManager?.controlUrl.path, '/upnp/control/CM');
      expect(
          parseDeviceDescription(_description, Uri.parse('http://192.168.1.20:8080/desc.xml'))
              .connectionManager,
          isNull);
    });

    test('a music track is announced to Chromecast and DLNA', () {
      const media = CastMedia(
          url: 'http://h/a.m4a',
          title: 'Song',
          mime: 'audio/mp4',
          audioOnly: true,
          artist: 'Singer & Co',
          image: 'https://i.ytimg.com/vi/x/hqdefault.jpg');
      expect(castMetadata(media), {
        'metadataType': 3,
        'title': 'Song',
        'artist': 'Singer & Co',
        'images': [
          {'url': 'https://i.ytimg.com/vi/x/hqdefault.jpg'}
        ],
      });
      expect(castMetadata(const CastMedia(url: 'u', title: 'Video')),
          {'metadataType': 0, 'title': 'Video'});
      final didl = didlLite(
          title: media.title,
          url: media.url,
          mime: media.mime,
          audio: true,
          artist: media.artist,
          image: media.image);
      expect(didl, contains('<upnp:class>object.item.audioItem.musicTrack</upnp:class>'));
      expect(didl, contains('<upnp:artist>Singer &amp; Co</upnp:artist>'));
      expect(didl, contains('<upnp:albumArtURI>https://i.ytimg.com/vi/x/hqdefault.jpg'));
      expect(didl, contains('protocolInfo="http-get:*:audio/mp4:'));
      expect(didlLite(title: 'V', url: 'u', mime: 'video/mp4'), contains('object.item.videoItem'));
    });

    test('the sound of a video is the best main AAC file, renewed by its format', () {
      Map<String, dynamic> audio(String id,
              {String codec = 'mp4a.40.2',
              String ext = 'm4a',
              num abr = 129,
              int? language,
              String? note,
              String protocol = 'https',
              Object? fragments}) =>
          {
            'format_id': id,
            'url': 'https://g/$id?expire=1893456000',
            'vcodec': 'none',
            'acodec': codec,
            'ext': ext,
            'abr': abr,
            'filesize': 3000000,
            'language_preference': language,
            'format_note': note,
            'protocol': protocol,
            'fragments': fragments,
          };
      final info = {
        'formats': [
          audio('139', abr: 49),
          audio('140-drc', note: 'DRC', language: 10),
          audio('140', language: 10),
          audio('140-dub'),
          audio('251', codec: 'opus', ext: 'webm', abr: 140, language: 10),
          audio('hls', protocol: 'm3u8_native', language: 10),
          audio('frag', fragments: <Object>[1], language: 10),
          audio('141', abr: 256),
        ],
      };
      final sound = castSoundFromYtDlp(info)!;
      expect((sound.format, sound.size), ('140', 3000000));
      expect(sound.expires, DateTime.fromMillisecondsSinceEpoch(1893456000 * 1000));
      final renewed = sound.renewedFrom({
        'formats': [
          for (final f in info['formats']!) {...f, 'url': '${f['url']}&n=2'}
        ]
      })!;
      expect(renewed.url, 'https://g/140?expire=1893456000&n=2');
      expect(sound.renewedFrom({'formats': <Object>[]}), isNull);
      expect(castSoundFromYtDlp({'formats': <Object>[]}), isNull);
      // A video only, or sound only in a format that cannot be sent, gives none.
      expect(
          castSoundFromYtDlp({
            'formats': [audio('251', codec: 'opus', ext: 'webm')]
          }),
          isNull);
    });

    test('Audio only is kept and older settings files lack it', () {
      expect(const AppPreferences().castAudioOnly, isFalse);
      final saved = AppPreferences.fromJson(
          jsonDecode(jsonEncode(const AppPreferences(castAudioOnly: true).toJson()))
              as Map<String, dynamic>);
      expect(saved.castAudioOnly, isTrue);
      expect(AppPreferences.fromJson(<String, dynamic>{}).castAudioOnly, isFalse);
      expect(AppPreferences.fromJson({'castAudioOnly': 'yes'}).castAudioOnly, isFalse);
    });
  });

  group('CastMessage', () {
    const message = CastMessage(
        source: 'sender-0',
        destination: 'receiver-0',
        namespace: castConnectionNamespace,
        payload: '{"type":"CONNECT"}');

    test('encodes the fields in protobuf order', () {
      final bytes = encodeCastMessage(message);
      expect(bytes.sublist(0, 4), [0x08, 0x00, 0x12, 8]);
      expect(utf8.decode(bytes.sublist(4, 12)), 'sender-0');
      expect(bytes.sublist(12, 14), [0x1A, 10]);
      // payload_type STRING then payload_utf8 (field 6) last.
      expect(bytes.sublist(bytes.length - 18 - 4, bytes.length - 18), [0x28, 0x00, 0x32, 18]);
      expect(utf8.decode(bytes.sublist(bytes.length - 18)), '{"type":"CONNECT"}');
    });

    test('round-trips, including long payloads', () {
      final decoded = decodeCastMessage(encodeCastMessage(message));
      expect(decoded.source, 'sender-0');
      expect(decoded.destination, 'receiver-0');
      expect(decoded.namespace, castConnectionNamespace);
      expect(decoded.json, {'type': 'CONNECT'});
      final long = CastMessage(
          source: 'a', destination: 'b', namespace: 'c', payload: jsonEncode({'t': 'é' * 300}));
      expect(decodeCastMessage(encodeCastMessage(long)).payload, long.payload);
    });

    test('frames with a big-endian length and reassembles split chunks', () {
      final one = frameCastMessage(message);
      final body = encodeCastMessage(message);
      expect(one.sublist(0, 4), [0, 0, 0, body.length]);
      final reader = CastFrameReader();
      final both = [...one, ...one];
      expect(reader.add(both.sublist(0, 3)), isEmpty);
      expect(reader.add(both.sublist(3, one.length + 5)), hasLength(1));
      expect(reader.add(both.sublist(one.length + 5)), hasLength(1));
      expect(() => CastFrameReader().add([0xFF, 0xFF, 0xFF, 0xFF]), throwsFormatException);
    });

    test('reads receiver and media status', () {
      final app = parseReceiverApp({
        'type': 'RECEIVER_STATUS',
        'status': {
          'applications': [
            {'appId': 'CC1AD845', 'transportId': 'web-5', 'sessionId': 'abc'},
          ],
        },
      }, defaultMediaReceiverId);
      expect(app?.transportId, 'web-5');
      expect(app?.sessionId, 'abc');
      expect(
          parseReceiverApp({
            'status': {'applications': <Object?>[]}
          }, defaultMediaReceiverId),
          isNull);
      final media = parseMediaStatus({
        'type': 'MEDIA_STATUS',
        'status': [
          {
            'mediaSessionId': 3,
            'playerState': 'PAUSED',
            'currentTime': 12.5,
            'media': {'duration': 200.0}
          },
        ],
      });
      expect(media?.sessionId, 3);
      expect(media?.status.state, CastState.paused);
      expect(media?.status.position, const Duration(milliseconds: 12500));
      expect(media?.status.duration, const Duration(seconds: 200));
      expect(parseMediaStatus({'status': <Object?>[]}), isNull);
    });
  });

  test('ChromecastDevice launches the receiver, loads and controls media', () async {
    final server = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(server.close);
    final received = <CastMessage>[];
    server.listen((socket) {
      final reader = CastFrameReader();
      void reply(String namespace, String source, Map<String, Object?> payload) =>
          socket.add(frameCastMessage(CastMessage(
              source: source,
              destination: 'sender-0',
              namespace: namespace,
              payload: jsonEncode(payload))));
      socket.listen((data) {
        for (final m in reader.add(data)) {
          received.add(m);
          final json = m.json!;
          final id = json['requestId'];
          switch (json['type']) {
            case 'LAUNCH':
              reply(castReceiverNamespace, 'receiver-0', {
                'type': 'RECEIVER_STATUS',
                'requestId': id,
                'status': {
                  'applications': [
                    {
                      'appId': defaultMediaReceiverId,
                      'transportId': 'web-1',
                      'sessionId': 'sess-1'
                    },
                  ],
                },
              });
            case 'LOAD':
              reply(castMediaNamespace, 'web-1', {
                'type': 'MEDIA_STATUS',
                'requestId': id,
                'status': [
                  {
                    'mediaSessionId': 7,
                    'playerState': 'BUFFERING',
                    'currentTime': 5.0,
                    'media': {'duration': 100.0}
                  },
                ],
              });
            case 'GET_STATUS':
              reply(castMediaNamespace, 'web-1', {
                'type': 'MEDIA_STATUS',
                'requestId': id,
                'status': [
                  {'mediaSessionId': 7, 'playerState': 'PLAYING', 'currentTime': 9.0},
                ],
              });
            case 'PLAY' || 'PAUSE' || 'SEEK':
              reply(castMediaNamespace, 'web-1',
                  {'type': 'MEDIA_STATUS', 'requestId': id, 'status': []});
            case 'STOP':
              reply(castReceiverNamespace, 'receiver-0',
                  {'type': 'RECEIVER_STATUS', 'requestId': id, 'status': {}});
          }
        }
      });
    });
    final device = ChromecastDevice(
      id: 'c1',
      name: 'Cast',
      address: InternetAddress.loopbackIPv4,
      port: server.port,
      connector: Socket.connect,
    );
    await device.load(
        const CastMedia(url: 'http://v/x.mp4', title: 'My video', start: Duration(seconds: 5)));
    final load = received.firstWhere((m) => m.json!['type'] == 'LOAD');
    expect(load.destination, 'web-1');
    expect(load.namespace, castMediaNamespace);
    expect(load.json!['media'], {
      'contentId': 'http://v/x.mp4',
      'contentType': 'video/mp4',
      'streamType': 'BUFFERED',
      'metadata': {'metadataType': 0, 'title': 'My video'},
    });
    expect(load.json!['currentTime'], 5.0);
    expect(received.first.json, {'type': 'CONNECT'});
    expect(received.first.destination, 'receiver-0');
    final status = await device.status();
    expect(status?.state, CastState.playing);
    expect(status?.position, const Duration(seconds: 9));
    expect(status?.duration, const Duration(seconds: 100));
    await device.pause();
    await device.seek(const Duration(seconds: 30));
    await device.play();
    final seek = received.firstWhere((m) => m.json!['type'] == 'SEEK');
    expect(seek.json!['mediaSessionId'], 7);
    expect(seek.json!['currentTime'], 30.0);
    await device.stop();
    expect(
        received.any((m) => m.json!['type'] == 'STOP' && m.json!['sessionId'] == 'sess-1'), isTrue);
    await expectLater(device.pause(), throwsA(isA<CastException>()));
  });

  group('what to cast', () {
    Map<String, dynamic> format(String id,
            {int? height,
            String v = 'avc1.4d401e',
            String a = 'mp4a.40.2',
            String ext = 'mp4',
            Object? fragments,
            String protocol = 'https',
            num tbr = 500}) =>
        {
          'format_id': id,
          'url': 'https://v/$id',
          'height': height,
          'vcodec': v,
          'acodec': a,
          'ext': ext,
          'protocol': protocol,
          'tbr': tbr,
          'fragments': fragments
        };

    test('picks the best progressive mp4 with sound from yt-dlp', () {
      final info = {
        'formats': [
          format('137', height: 1080, a: 'none'),
          format('140', v: 'none'),
          format('18', height: 360),
          format('22', height: 720),
          format('hls', height: 1080, protocol: 'm3u8_native'),
          format('webm', height: 1080, v: 'vp9', ext: 'webm'),
          format('frag', height: 1080, fragments: <Object>[1]),
          format('4k', height: 2160, v: 'av01.0.12M.08'),
        ],
      };
      expect(castSourceFromYtDlp(info)?.url, 'https://v/22');
      expect(castSourceFromYtDlp(info)?.height, 720);
      expect(
          castSourceFromYtDlp({
            'formats': [format('webm', height: 720, ext: 'webm')]
          }),
          isNull);
      expect(castSourceFromYtDlp({}), isNull);
    });

    test('what to cast joins the best picture up to the cast quality with the main sound', () {
      Map<String, dynamic> f(String id,
              {String v = 'none',
              String a = 'none',
              int? h,
              int fps = 30,
              String ext = 'mp4',
              num? size = 1000,
              int lang = -1,
              int abr = 0,
              String note = '',
              int clen = 1000}) =>
          {
            'format_id': id,
            'url': 'https://g/$id?clen=$clen',
            'protocol': 'https',
            'vcodec': v,
            'acodec': a,
            if (h != null) 'height': h,
            'fps': fps,
            'ext': ext,
            if (size != null) 'filesize': size,
            'language_preference': lang,
            'abr': abr,
            'format_note': note,
          };
      final info = {
        'formats': [
          f('18', v: 'avc1.42001E', a: 'mp4a.40.2', h: 360),
          f('137', v: 'avc1.640028', h: 1080),
          f('299', v: 'avc1.64002a', h: 1080, fps: 60),
          f('264', v: 'avc1.640032', h: 1440),
          f('248', v: 'vp9', h: 1080, ext: 'webm'),
          f('315', v: 'vp9', h: 2160, fps: 60, ext: 'webm'),
          f('401', v: 'av01.0.13M.08', h: 2160, fps: 60),
          f('571', v: 'av01.0.16M.08', h: 4320, fps: 60),
          f('136', v: 'avc1.4d401f', h: 720, size: null),
          f('140-drc', a: 'mp4a.40.2', ext: 'm4a', lang: 10, abr: 129, note: 'DRC'),
          f('140', a: 'mp4a.40.2', ext: 'm4a', lang: 10, abr: 129),
          f('140-dub', a: 'mp4a.40.2', ext: 'm4a', abr: 129),
          f('251', a: 'opus', ext: 'webm', lang: 10, abr: 140),
        ],
      };
      final split = castSplitFromYtDlp(info)!;
      expect(split.video, startsWith('https://g/299?'));
      expect((split.fps, split.codec, split.fitsTransportStream), (60, 'h264', true));
      final uhd = castSplitFromYtDlp(info, maxHeight: 2160)!;
      expect((uhd.video.split('?').first, uhd.codec, uhd.fitsTransportStream),
          ('https://g/315', 'vp9', false));
      expect(castSplitFromYtDlp(info, maxHeight: 4320)!.codec, 'av1');
      final qhd = castSplitFromYtDlp(info, maxHeight: 1440)!;
      expect((qhd.height, qhd.codec, qhd.videoFormat), (1440, 'h264', '264'));
      final hd = castSplitFromYtDlp(info, maxHeight: 720)!;
      expect((hd.height, hd.codec, hd.videoFormat), (720, 'h264', '136'));
      expect((split.videoFormat, split.audioFormat), ('299', '140'));
      final renewed = split.renewedFrom({
        'formats': [
          {'format_id': '299', 'url': 'https://g/299?expire=2000000000'},
          {'format_id': '140', 'url': 'https://g/140?new'},
        ],
      })!;
      expect((renewed.video, renewed.audio, renewed.videoFormat),
          ('https://g/299?expire=2000000000', 'https://g/140?new', '299'));
      expect(renewed.expires, DateTime.fromMillisecondsSinceEpoch(2000000000 * 1000));
      expect(
          split.renewedFrom({
            'formats': [
              {'format_id': '299', 'url': 'https://x'}
            ]
          }),
          isNull);
      expect(split.audio, startsWith('https://g/140?'));
      expect((split.height, split.videoSize, split.audioSize), (1080, 1000, 1000));
      // The size can come from the address alone.
      final bare = castSplitFromYtDlp({
        'formats': [
          f('136', v: 'avc1.4d401f', h: 720, size: null, clen: 5000),
          f('140', a: 'mp4a.40.2', ext: 'm4a', abr: 129)
        ]
      })!;
      expect((bare.height, bare.videoSize), (720, 5000));
      expect(
          castSplitFromYtDlp({
            'formats': [f('137', v: 'avc1.640028', h: 1080)]
          }),
          isNull);
    });

    test('skips muxed streams in a disabled codec', () {
      final info = {
        'formats': [format('22', height: 720), format('av1mux', height: 1080, v: 'av01.0.08M.08')]
      };
      expect(castSourceFromYtDlp(info)?.url, 'https://v/22');
      expect(
          castSourceFromYtDlp(info,
              settings: const PlayerSettings(disabledCodecs: {VideoCodec.h264}))?.url,
          'https://v/av1mux');
      expect(
          castSourceFromYtDlp({
            'formats': [format('22', height: 720)]
          }, settings: const PlayerSettings(disabledCodecs: {VideoCodec.h264})),
          isNull);
    });

    test('picks a muxed stream from Piped and Invidious answers', () {
      final piped = PipedVideo.fromJson('https://p', {
        'videoStreams': [
          {
            'url': 'https://p/v1080',
            'codec': 'avc1.640028',
            'height': 1080,
            'videoOnly': true,
            'mimeType': 'video/mp4'
          },
          {
            'url': 'https://p/m360',
            'codec': 'avc1.42001E',
            'height': 360,
            'videoOnly': false,
            'mimeType': 'video/mp4',
            'bitrate': 500000
          },
          {
            'url': 'https://p/m720',
            'codec': 'avc1.64001F',
            'height': 720,
            'videoOnly': false,
            'mimeType': 'video/mp4',
            'bitrate': 900000
          },
          {
            'url': 'https://p/mwebm',
            'codec': 'vp9',
            'height': 1080,
            'videoOnly': false,
            'mimeType': 'video/webm'
          },
        ],
        'audioStreams': <Object?>[],
      });
      expect(piped.muxed.map((s) => s.url), ['https://p/m360', 'https://p/m720']);
      expect(castSourceFromRelay(piped)?.url, 'https://p/m720');
      final invidious = parseInvidiousVideo('https://inv.example', {
        'adaptiveFormats': <Object?>[],
        'formatStreams': [
          {
            'url': '/videoplayback?id=1',
            'type': 'video/mp4; codecs="avc1.64001F, mp4a.40.2"',
            'size': '1280x720',
            'qualityLabel': '720p'
          },
        ],
      });
      expect(castSourceFromRelay(invidious)?.url, 'https://inv.example/videoplayback?id=1');
      expect(castSourceFromRelay(const PipedVideo(server: 's', video: [], audio: [])), isNull);
    });
  });

  group('CastController', () {
    test('starts, controls and ends a session', () async {
      final device = _FakeCastDevice();
      final controller = CastController();
      addTearDown(controller.dispose);
      await controller.start(
          device, const CastMedia(url: 'http://v', title: 'T', start: Duration(seconds: 3)),
          videoId: 'abc');
      expect(controller.active, isTrue);
      expect(controller.status?.position, const Duration(seconds: 3));
      await controller.togglePlay();
      expect(device.calls, ['load http://v', 'play']);
      await controller.togglePlay();
      expect(device.calls.last, 'pause');
      await controller.seek(const Duration(seconds: 20));
      expect(controller.status?.position, const Duration(seconds: 20));
      final at = await controller.stop();
      expect(at, const Duration(seconds: 20));
      expect(device.calls.last, 'stop');
      expect(controller.active, isFalse);
      expect(await controller.stop(), isNull);
    });

    test('of two devices picked at once, only the newest keeps the session', () async {
      final first = _SlowCastDevice(), second = _FakeCastDevice();
      final controller = CastController();
      addTearDown(controller.dispose);
      final starting = controller.start(first, const CastMedia(url: 'http://a', title: 'A'));
      await controller.start(second, const CastMedia(url: 'http://b', title: 'B'));
      first.loaded.complete();
      await starting;
      expect(controller.device, same(second));
      expect(first.calls.last, 'close');
    });

    test('polls less often while the window is hidden', () async {
      final controller = CastController();
      addTearDown(controller.dispose);
      expect(controller.pollInterval, const Duration(seconds: 1));
      controller.windowHidden = true;
      expect(controller.pollInterval, const Duration(seconds: 5));
      await controller.start(_FakeCastDevice(), const CastMedia(url: 'http://v', title: 'T'));
      controller.windowHidden = false;
      expect(controller.pollInterval, const Duration(seconds: 1));
      await controller.stop();
      expect(controller.active, isFalse);
    });

    test('a joined stream is started again to seek and counts from its offset', () async {
      final device = _FakeCastDevice();
      final controller = CastController();
      addTearDown(controller.dispose);
      late CastMedia Function(Duration) joined;
      joined = (at) => CastMedia(
          url: 'http://lan/${at.inSeconds}.ts',
          title: 'T',
          offset: at - const Duration(seconds: 2),
          duration: const Duration(minutes: 5),
          restart: (at) async => joined(at));
      await controller.start(device, joined(const Duration(seconds: 10)));
      expect(controller.status?.position, const Duration(seconds: 8));
      expect(controller.status?.duration, const Duration(minutes: 5));
      await controller.seek(const Duration(seconds: 60));
      expect(device.calls, ['load http://lan/10.ts', 'load http://lan/60.ts']);
      expect(controller.status?.position, const Duration(seconds: 58));
      device.next = const CastStatus(
          state: CastState.playing, position: Duration(seconds: 3), duration: Duration(seconds: 9));
      for (var i = 0; i < 50 && controller.status?.position != const Duration(seconds: 61); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
      }
      expect(controller.status?.position, const Duration(seconds: 61));
      expect(controller.status?.duration, const Duration(minutes: 5));
    });

    test('a failed load leaves no session and reports the message', () async {
      final controller = CastController();
      addTearDown(controller.dispose);
      await expectLater(controller.start(_FailingDevice(), const CastMedia(url: 'u', title: 't')),
          throwsA(isA<CastException>()));
      expect(controller.active, isFalse);
    });
  });
}

class _FailingDevice extends _FakeCastDevice {
  @override
  Future<void> load(CastMedia media) => Future.error(const CastException('refused'));
}
