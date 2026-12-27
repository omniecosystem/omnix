/// The transport to a single native Storage bridge and its handle registry.
///
/// Handles must not be transferred between different bridge libraries.
abstract interface class OmnixStorageTransport {
  /// Opens a dedicated, absolute database file path.
  Future<BigInt> open(String path);

  /// Executes a snapshot operation without exposing SQL.
  Future<String> request(BigInt id, String operation, String payload);

  /// Releases a handle owned by this transport.
  Future<void> close(BigInt id);
}
