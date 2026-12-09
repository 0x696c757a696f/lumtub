import 'dart:io';

import 'package:flutter/painting.dart';

ImageProvider skinFileImage(String path) => FileImage(File(path));
