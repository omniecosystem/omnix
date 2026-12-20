import 'package:flutter_rust_bridge_hooks/flutter_rust_bridge_hooks.dart';
import 'package:code_assets/code_assets.dart';
import '../tool/src/component_selection.dart';
import '../tool/src/android_toolchain.dart';
import '../tool/src/sqlite_native_assets.dart';
import '../tool/src/prebuilt_bridge.dart';

void main(List<String> args) async {
  await build(args, (input, output) async {
    if (!input.config.buildCodeAssets) return;
    final features = selectStorageFeatures({
      'engines': input.userDefines['engines'] ?? const ['sqlite'],
      'adapters': input.userDefines['adapters'],
    });
    if (await bundlePrebuiltBridge(input, output, features)) return;
    await buildSqliteNativeAssets(
      input: input,
      output: output,
      builder: FlutterRustBridgeNativeAssetsBuilder(
        cratePath: 'rust',
        enableDefaultFeatures: false,
        features: features,
        extraCargoEnvironmentVariables: androidToolchainEnvironment(
          input.config.code,
        ),
      ),
    );
  });
}
