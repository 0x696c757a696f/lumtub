import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/decoder_status.dart';

void main() {
  test('libmpv reports no hardware decoder as software decoding', () {
    expect(DecoderStatus.fromMpv('no'), const DecoderStatus.software());
    expect(DecoderStatus.fromMpv(''), const DecoderStatus.software());
    expect(DecoderStatus.fromMpv('d3d11va'), const DecoderStatus.hardware('d3d11va'));
  });

  test('normalises libmpv codec names', () {
    expect(DecoderStatus.codecKey('libdav1d (AV1)'), 'av1');
    expect(DecoderStatus.codecKey('vp9'), 'vp9');
    expect(DecoderStatus.codecKey('h264 (AVC)'), 'h264');
    expect(DecoderStatus.codecKey('hevc'), isNull);
  });

  test('rejects malformed stored values', () {
    expect(DecoderStatus.fromJson({'kind': 'hardware'}), isNull);
    expect(DecoderStatus.fromJson({'kind': 'magic'}), isNull);
    expect(DecoderStatus.fromJson('d3d11va; quit'), isNull);
  });

  test('hardware decoding crops the padded edges and keeps the shape', () {
    expect(DecoderStatus.paddingCrop(1920, 1080, hardware: true), '1913x1076+3+0');
    expect(DecoderStatus.paddingCrop(640, 360, hardware: true), '633x356+3+0');
    expect(DecoderStatus.paddingCrop(854, 480, hardware: true), '847x476+0+0');
    expect(DecoderStatus.paddingCrop(1280, 768, hardware: true), '');
    expect(DecoderStatus.paddingCrop(3840, 2160, hardware: true), '3833x2156+3+0');
    expect(DecoderStatus.paddingCrop(1920, 1080, hardware: false), '');
    expect(DecoderStatus.paddingCrop(0, 0, hardware: true), '');
    expect(DecoderStatus.paddingCrop(1920, 1080, hardware: true, fast: true), '1906x1072+7+0');
    expect(DecoderStatus.paddingCrop(640, 360, hardware: true, fast: true), '626x352+7+0');
    expect(DecoderStatus.paddingCrop(1280, 720, hardware: true, fast: true), '1273x716+3+0');
    expect(DecoderStatus.paddingCrop(1080, 1920, hardware: true), '1076x1913+0+3');
    expect(DecoderStatus.paddingCrop(1920, 800, hardware: true), '1910x796+5+0');
  });

  test('the crop keeps the picture\'s shape, so the player shows no bars', () {
    for (final (w, h) in [(1920, 1080), (1280, 720), (3840, 2160), (1080, 1920), (854, 480)]) {
      for (final fast in [false, true]) {
        final crop = DecoderStatus.paddingCrop(w, h, hardware: true, fast: fast);
        final size = RegExp(r'^(\d+)x(\d+)').firstMatch(crop)!;
        final shape = int.parse(size[1]!) / int.parse(size[2]!);
        expect((shape / (w / h) - 1).abs(), lessThan(0.001), reason: '$w x $h $crop');
      }
    }
  });
}
