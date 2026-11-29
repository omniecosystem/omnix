import 'dart:convert';
import 'package:omnix/omnix.dart';
import 'package:test/test.dart';
import 'interaction_session_test.dart' show Transport;

class ConfiguredTransport extends Transport
    implements OmnixRuntimeConfigurationTransport {
  OmnixLiteRtLmOptions? options;
  @override
  OmnixSessionTransport withRuntimeConfiguration(OmnixLiteRtLmOptions options) {
    this.options = options;
    return this;
  }
}

void main() {
  test('GPU scheduling is opt-in and accepts only positive int32 values', () {
    expect(
      jsonDecode(
        const OmnixLiteRtLmOptions().encode(),
      ).containsKey('kernelBatchSize'),
      isFalse,
    );
    expect(
      jsonDecode(
        const OmnixLiteRtLmOptions(
          backend: OmnixLiteRtLmBackend.gpu,
          kernelBatchSize: 2,
        ).encode(),
      )['kernelBatchSize'],
      2,
    );
    for (final size in [0, -1, 2147483648]) {
      expect(
        () => OmnixLiteRtLmOptions(
          backend: OmnixLiteRtLmBackend.gpu,
          kernelBatchSize: size,
        ).encode(),
        throwsArgumentError,
      );
    }
    for (final backend in [
      OmnixLiteRtLmBackend.cpu,
      OmnixLiteRtLmBackend.npu,
    ]) {
      expect(
        () =>
            OmnixLiteRtLmOptions(backend: backend, kernelBatchSize: 2).encode(),
        throwsArgumentError,
      );
    }
  });
  test('speculation and startup diagnostics are opt-in', () {
    final defaults = jsonDecode(const OmnixLiteRtLmOptions().encode());
    expect(defaults.containsKey('speculativeDecoding'), isFalse);
    expect(defaults.containsKey('initializationDiagnostics'), isFalse);
    expect(defaults.containsKey('performanceDiagnostics'), isFalse);
    for (final enabled in [true, false]) {
      final options = jsonDecode(
        OmnixLiteRtLmOptions(
          speculativeDecoding: enabled,
          initializationDiagnostics: true,
          performanceDiagnostics: true,
        ).encode(),
      );
      expect(options['speculativeDecoding'], enabled);
      expect(options['initializationDiagnostics'], isTrue);
      expect(options['performanceDiagnostics'], isTrue);
    }
  });
  test('prefill is explicit and reaches the runtime configuration', () {
    expect(
      jsonDecode(
        const OmnixLiteRtLmOptions().encode(),
      ).containsKey('prefillOnInit'),
      isFalse,
    );
    expect(
      jsonDecode(
        const OmnixLiteRtLmOptions(prefillOnInit: true).encode(),
      )['prefillOnInit'],
      isTrue,
    );
  });
  test('all backends are explicit, with no automatic fallback', () async {
    for (final backend in OmnixLiteRtLmBackend.values) {
      final transport = ConfiguredTransport();
      final engine = await OmnixCognitiveEngine.open(
        runtimes: ['litertlm'],
        transport: transport,
        litertlm: OmnixLiteRtLmOptions(backend: backend),
      );
      expect(jsonDecode(transport.options!.encode())['backend'], backend.name);
      await engine.close();
    }
  });
  test('incompatible configuration fails before opening a transport', () async {
    expect(
      () => const OmnixLiteRtLmOptions(
        backend: OmnixLiteRtLmBackend.gpu,
        dispatchDirectory: 'unused',
      ).encode(),
      throwsArgumentError,
    );
    await expectLater(
      OmnixCognitiveEngine.open(
        runtimes: ['llamacpp'],
        transport: ConfiguredTransport(),
        litertlm: const OmnixLiteRtLmOptions(),
      ),
      throwsArgumentError,
    );
    await expectLater(
      OmnixCognitiveEngine.open(
        runtimes: ['litertlm'],
        transport: Transport(),
        litertlm: const OmnixLiteRtLmOptions(backend: OmnixLiteRtLmBackend.gpu),
      ),
      throwsUnsupportedError,
    );
  });
}
