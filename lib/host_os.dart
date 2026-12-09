/// Which system Lumtub runs on, readable in a browser too (where dart:io's
/// Platform throws): there it is none of them. The web build is only the
/// skin preview on the website.
library;

export 'host_os_io.dart' if (dart.library.js_interop) 'host_os_web.dart';
