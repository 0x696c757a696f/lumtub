/// A picture from a skin the user added: a file on disk, or in the
/// website's skin preview one dropped into the page.
library;

export 'skin_file_image_io.dart' if (dart.library.js_interop) 'skin_file_image_web.dart';
