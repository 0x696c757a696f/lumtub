import 'dart:io';

import 'package:flutter/services.dart';

import 'app_log.dart';
import 'native_core.dart';

/// What every yt-dlp run is given so that its own HTTPS follows 证书来源
/// and 抗量子加密 as the core's does: Lumtub's plugin (python/lumtub_tls.py)
/// loads the chosen certificate authorities, and an OpenSSL configuration
/// sets the key exchange groups and TLS versions.
///
/// yt-dlp's builds carry OpenSSL 3.5. 优先 offers X25519MLKEM768 first
/// with a P-384 key share beside it, so a server without the hybrid takes
/// P-384 at once; X25519 and P-256 come last (the December 2026 NSA/CISA
/// advisory against 256-bit curves). 关闭 leaves the hybrid out, 必须
/// offers nothing else and no TLS 1.2.
abstract final class YtDlpTls {
  static const asset = 'python/lumtub_tls.py';

  /// The folder to pass with --plugin-dirs; null before [configure] or
  /// when the plugin could not be written.
  static String? plugins;

  /// Added to every yt-dlp run's environment.
  static Map<String, String> environment = const {};

  /// What a yt-dlp run inside the app's own Python (iOS) is given: the
  /// plugin is loaded once by the runner, and OPENSSL_CONF would come too
  /// late, so Python sets the groups itself.
  static Map<String, String> get inProcess {
    final folder = plugins;
    final sep = Platform.pathSeparator;
    return {
      for (final entry in environment.entries)
        if (entry.key != 'OPENSSL_CONF') entry.key: entry.value,
      if (folder != null)
        'LUMTUB_TLS_PLUGIN':
            [folder, 'lumtub_tls', 'yt_dlp_plugins', 'extractor', 'lumtub_tls.py'].join(sep),
    };
  }

  static String? _source;

  /// Writes the plugin, the certificate list of [roots] (less the
  /// authorities of the countries in [restrict]), the chain checks and the
  /// OpenSSL configuration of [quantum] under [folder].
  static Future<void> configure(Directory folder,
      {required String roots, required String quantum, List<String> restrict = const []}) async {
    final sep = Platform.pathSeparator;
    try {
      _source ??= await rootBundle.loadString(asset);
      plugins = writePlugin(folder, _source!);
    } catch (e) {
      logWarn('Could not set up the yt-dlp TLS plugin: $e');
      plugins = null;
    }
    final env = <String, String>{};
    try {
      final tls = Directory('${folder.path}${sep}tls')..createSync(recursive: true);
      final pem = NativeCore.rootsPem(roots, restrict: restrict);
      if (pem != null) {
        final file = File('${tls.path}${sep}roots-$roots.pem');
        _writeIfChanged(file, pem);
        env['LUMTUB_CA_FILE'] = file.path;
        env['LUMTUB_CA_ONLY'] = roots == 'system' ? '0' : '1';
      } else if (roots != 'system') {
        // The list could not be had: nothing is trusted rather than
        // everything yt-dlp would trust.
        env['LUMTUB_CA_FILE'] = '${tls.path}${sep}roots-$roots.pem';
        env['LUMTUB_CA_ONLY'] = '1';
        logWarn('No $roots certificate list for yt-dlp; its HTTPS will fail');
      }
      // The plugin checks every chain it verified against these, as the
      // core does: Google's pins (not with the system's store), the trust
      // policy's distrusted keys and the restricted countries' root keys.
      final checks = NativeCore.tlsChecks(pinned: roots != 'system', restrict: restrict);
      if (checks != null) {
        final file = File('${tls.path}${sep}checks.json');
        _writeIfChanged(file, checks);
        env['LUMTUB_PINS'] = file.path;
      }
      if (restrict.isNotEmpty) env['LUMTUB_RESTRICT'] = restrict.join(',');
      final file = File('${tls.path}${sep}openssl-$quantum.cnf');
      _writeIfChanged(file, opensslConfig(quantum));
      env['OPENSSL_CONF'] = file.path;
      env['LUMTUB_PQ'] = quantum;
    } catch (e) {
      logWarn('Could not write yt-dlp TLS settings: $e');
    }
    environment = Map.unmodifiable(env);
  }

  /// Writes [source] where --plugin-dirs [folder]/yt-dlp-tls finds it and
  /// gives back that folder.
  static String writePlugin(Directory folder, String source) {
    final sep = Platform.pathSeparator;
    final root = '${folder.path}${sep}yt-dlp-tls';
    final file =
        File([root, 'lumtub_tls', 'yt_dlp_plugins', 'extractor', 'lumtub_tls.py'].join(sep));
    file.parent.createSync(recursive: true);
    _writeIfChanged(file, source);
    return root;
  }

  /// The key exchange groups of 抗量子加密 [quantum], most wanted first,
  /// as OpenSSL reads them. A `*` marks a group that gets a key share in
  /// the first hello (OpenSSL 3.5; an older one ignores the whole line and
  /// keeps its defaults). The same lists are in python/lumtub_tls.py.
  static String groups(String quantum) => switch (quantum) {
        'off' => 'secp384r1:secp521r1:X448:X25519:secp256r1:ffdhe3072',
        'require' => 'X25519MLKEM768:SecP256r1MLKEM768',
        _ => '*X25519MLKEM768:*secp384r1:secp521r1:X448:X25519:secp256r1:ffdhe3072',
      };

  /// The OpenSSL configuration for 抗量子加密 [quantum].
  static String opensslConfig(String quantum) {
    final lines = [
      'Groups = ${groups(quantum)}',
      if (quantum == 'require') 'MinProtocol = TLSv1.3',
    ];
    return [
      'openssl_conf = lumtub_init',
      '',
      '[lumtub_init]',
      'ssl_conf = lumtub_ssl',
      '',
      '[lumtub_ssl]',
      'system_default = lumtub_tls',
      '',
      '[lumtub_tls]',
      ...lines,
      '',
    ].join('\n');
  }

  /// [arguments] of a yt-dlp run with the plugin folder after the leading
  /// [lead] isolation arguments (--no-plugin-dirs would clear it).
  static List<String> withPlugin(List<String> arguments, int lead) {
    final folder = plugins;
    if (folder == null) return arguments;
    return [...arguments.take(lead), '--plugin-dirs', folder, ...arguments.skip(lead)];
  }

  static void _writeIfChanged(File file, String text) {
    if (file.existsSync() && file.readAsStringSync() == text) return;
    file.writeAsStringSync(text, flush: true);
  }
}
