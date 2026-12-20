import 'dart:io';

import 'package:flutter_rust_bridge_hooks/flutter_rust_bridge_hooks.dart';
import 'package:path/path.dart' as p;

import 'sqlite_build_cache.dart';

Future<void> buildSqliteNativeAssets({
  required FlutterRustBridgeNativeAssetsBuilder builder,
  required BuildInput input,
  required BuildOutputBuilder output,
}) async {
  try {
    await builder.run(input: input, output: output);
  } on RustBuildException catch (error) {
    if (!Platform.isWindows) rethrow;
    final target = sqliteTargetFromMissingBindings(
      error.toString(),
      temporaryDirectory: Directory.systemTemp,
      configuration: p.basename(p.fromUri(input.outputDirectory)),
    );
    if (target == null ||
        !p.isWithin(
          await Directory.systemTemp.resolveSymbolicLinks(),
          await target.resolveSymbolicLinks(),
        )) {
      rethrow;
    }
    // Retry only this exact missing-generated-file failure, once. Ordinary
    // compiler errors propagate, including any failure of the recovery build.
    await withSqliteBuildCache(
      target: target,
      log: stderr.writeln,
      build: () => builder.run(input: input, output: output),
    );
  }
}
