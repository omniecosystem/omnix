import 'message.dart';
import 'output.dart';

/// Optional support for explicit native reasoning and separate output channels.
abstract interface class OmnixCoreThinkingTransport {
  Future<BigInt> startThinkingConversation(
    BigInt modelId,
    String? systemPrompt,
    int maxOutputTokens,
    String? samplingJson,
  );
  Stream<OmnixCoreOutput> sendMessageEvents(
    BigInt id,
    List<OmnixInputPart> parts,
  );
}

/// Optional transport support for changing future reasoning on a live conversation.
abstract interface class OmnixCoreThinkingConfigurationTransport {
  Future<void> setThinking(BigInt id, bool enabled);
}

/// Optional support for Rust-validated restoration with a future reasoning setting.
abstract interface class OmnixCoreThinkingRestorationTransport {
  Future<String> restoreThinking(BigInt id, String snapshot, bool enabled);
}

/// The replaceable transport to a single native Core handle registry.
abstract interface class OmnixCoreTransport {
  /// Reports the platforms qualified for the compiled runtime adapter.
  Future<List<String>> supportedPlatforms();

  /// Loads host-approved native artifacts implementing the pinned C ABI.
  Future<BigInt> loadTrustedModel(
    String libraryPath,
    String modelPath,
    int contextTokens,
  );

  /// Starts a text conversation on a loaded model.
  Future<BigInt> startConversation(
    BigInt modelId,
    String? systemPrompt,
    int maxOutputTokens,
  );

  /// Sends one text turn and returns its complete response.
  Future<String> send(BigInt conversationId, String text);

  /// Releases one model handle without invalidating existing conversations.
  Future<void> closeModel(BigInt modelId);

  /// Releases one conversation handle.
  Future<void> closeConversation(BigInt conversationId);
}

abstract interface class OmnixCoreSamplingTransport
    implements OmnixCoreTransport {
  Future<BigInt> startSampledConversation(
    BigInt modelId,
    String? systemPrompt,
    int maxOutputTokens,
    String samplingJson,
  );
}

abstract interface class OmnixCoreReconfigurationTransport {
  Future<void> reconfigureConversation(
    BigInt id,
    int tokens,
    String? samplingJson,
  );
}

/// The optional streaming transport with an out-of-band stop signal.
abstract interface class OmnixCoreStreamingTransport
    implements OmnixCoreTransport {
  /// Delivers ordered text deltas until native generation ends.
  Stream<String> sendStream(BigInt conversationId, String text);

  /// Requests stopping the active native turn without waiting on its lock.
  Future<void> cancelGeneration(BigInt conversationId);
}

/// The optional transport for header-based native runtime selection.
abstract interface class OmnixCoreRoutedTransport
    implements OmnixCoreTransport {
  /// Loads a local container using a compiled or explicitly trusted runtime.
  Future<BigInt> loadRoutedModel(
    String modelPath,
    String? libraryPath,
    int contextTokens,
  );
}

/// The optional transport for explicit native optimized cache configuration.
abstract interface class OmnixCoreConfiguredTransport
    implements OmnixCoreRoutedTransport {
  /// Loads a model using an existing host-owned optimized cache directory.
  Future<BigInt> loadConfiguredModel(
    String modelPath,
    String? libraryPath,
    int contextTokens,
    bool images,
    bool audio,
    String cacheDirectory,
  );
}

/// The optional transport for exporting and restoring native text history.
abstract interface class OmnixCoreHistoryTransport
    implements OmnixCoreTransport {
  /// Exports history, or restores [snapshot] into a fresh conversation.
  Future<String> conversationHistory(BigInt conversationId, String? snapshot);
}

/// The optional transport for explicitly enabled native media input.
abstract interface class OmnixCoreMediaTransport
    implements OmnixCoreStreamingTransport, OmnixCoreRoutedTransport {
  /// Loads a model with the requested encoder backends enabled.
  Future<BigInt> loadMediaModel(
    String modelPath,
    String? libraryPath,
    int contextTokens,
    bool images,
    bool audio,
  );

  /// Sends ordered text and encoded media parts.
  Future<String> sendMessage(BigInt conversationId, List<OmnixInputPart> parts);

  /// Streams a response to ordered text and encoded media parts.
  Stream<String> sendMessageStream(
    BigInt conversationId,
    List<OmnixInputPart> parts,
  );
}

/// The optional transport for independently owned leases on compatible engines.
abstract interface class OmnixCoreSharedTransport
    implements OmnixCoreMediaTransport, OmnixCoreConfiguredTransport {
  /// Acquires an engine without sharing conversation histories or permissions.
  Future<BigInt> loadSharedModel(
    String modelPath,
    String? libraryPath,
    int contextTokens,
    bool images,
    bool audio,
    String? cacheDirectory,
  );

  /// Reports shared engines retained in this native binding registry.
  Future<int> sharedModelCount();
}
