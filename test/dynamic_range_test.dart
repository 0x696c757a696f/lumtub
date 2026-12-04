import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/dynamic_range.dart';

void main() {
  test('only PQ and HLG count as HDR', () {
    expect(DynamicRange.isHdrTransfer('pq'), isTrue);
    expect(DynamicRange.isHdrTransfer('hlg'), isTrue);
    expect(DynamicRange.isHdrTransfer('bt.1886'), isFalse);
    expect(DynamicRange.isHdrTransfer(''), isFalse);
  });

  test('HDR is said only when the system confirms it', () {
    const unconfirmed = DynamicRange(
        transfer: 'pq', primaries: 'bt.2020', screen: ['pq', 'hlg'], path: DynamicRangePath.direct);
    expect(unconfirmed.outputLabel, isNot('HDR'));
    expect(unconfirmed.copyWith(output: DynamicRangeOutput.nativeHdr).outputLabel, 'HDR');
  });

  test('labels name the video and the screen', () {
    const range = DynamicRange(transfer: 'pq', primaries: 'bt.2020', screen: ['pq', 'hlg']);
    expect(range.videoLabel, 'HDR10 (PQ) · BT.2020');
    expect(range.screenLabel, 'HDR10, HLG');
    expect(const DynamicRange().screenLabel, isNot(contains('HDR')));
  });
}
