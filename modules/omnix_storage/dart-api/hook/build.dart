import 'package:flutter_rust_bridge_hooks/flutter_rust_bridge_hooks.dart';
import 'package:code_assets/code_assets.dart';
import 'component_selection.dart';
import 'android_toolchain.dart';
import 'sqlite_native_assets.dart';

void main(List<String> args) async {
  await build(args, (input, output) async {
    if (!input.config.buildCodeAssets) return;
    final features = selectStorageFeatures({
      'engines': input.userDefines['engines'],
      'adapters': input.userDefines['adapters'],
    });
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
