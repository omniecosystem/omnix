import 'dart:io';

import 'package:path/path.dart' as p;
import 'package:test/test.dart';

void main() {
  test('pub.dev hook directory contains only the build entry point', () {
    // The registry rejects helper files here even when the dry run succeeds.
    final entries = Directory('hook').listSync().map((e) => p.basename(e.path));
    expect(entries, ['build.dart']);
  });
}
