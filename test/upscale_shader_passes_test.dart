import 'package:flutter_test/flutter_test.dart';
import 'package:lumtub/upscale_shaders.dart';

void main() {
  const names = {'RAVU-Lite-AR (step1, r3)', 'RAVU-Lite-AR (step2, r3)'};

  test('finds the passes the gpu renderer names user shader', () {
    const json = '{"fresh":[{"desc":"user shader: RAVU-Lite-AR (step1, r3) (LUMA)"}, '
        '{"desc":"user shader: RAVU-Lite-AR (step2, r3) (LUMA)"},{"desc":"output to screen"}],"redraw":[]}';
    expect(shaderPasses(json, names), names);
  });

  test('finds the passes gpu-next names by the shader alone', () {
    const json =
        '{"fresh":[{"desc":"RAVU-Lite-AR (step1, r3)"},{"desc":"RAVU-Lite-AR (step2, r3)"}, '
        '{"desc":"scaling (ewa_lanczossharp), color mapping"}],"redraw":[]}';
    expect(shaderPasses(json, names), names);
  });

  test('finds none when the renderer ran only its own passes or the reply is not JSON', () {
    expect(shaderPasses('{"fresh":[{"desc":"scaling (spline36)"}]}', names), isEmpty);
    expect(shaderPasses('not json', names), isEmpty);
    expect(shaderPasses('[]', names), isEmpty);
  });
}
