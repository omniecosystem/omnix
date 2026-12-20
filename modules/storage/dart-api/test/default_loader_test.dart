import 'package:omnix_storage/src/rust/frb_generated.dart';
import 'package:test/test.dart';

void main() {
  test('default loader uses the packaged native Storage library', () {
    expect(
      RustLib.kDefaultExternalLibraryLoaderConfig.stem,
      'omnix_storage_bridge',
      reason: 'Check cargo metadata before regenerating the bridge.',
    );
  });
}
