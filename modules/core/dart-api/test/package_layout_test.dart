import 'dart:io';
import 'dart:isolate';

import 'package:path/path.dart' as p;
import 'package:test/test.dart';

void main() {
  test('pub.dev hook directory contains only the build entry point', () async {
    // The registry rejects helper files here even when the dry run succeeds.
    final library = await Isolate.resolvePackageUri(
      Uri.parse('package:omnix_core/omnix_core.dart'),
    );
    final hooks = Directory.fromUri(library!.resolve('../hook/'));
    final entries = hooks.listSync().map((e) => p.basename(e.path));
    expect(entries, ['build.dart']);
  });
}
