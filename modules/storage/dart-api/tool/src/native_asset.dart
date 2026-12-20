// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:async';
import 'dart:io';
import 'package:crypto/crypto.dart';

Directory _cacheRoot() {
  final env = Platform.environment;
  final override = env['OMNIX_NATIVE_CACHE'];
  if (override != null && override.isNotEmpty) return Directory(override);
  final home = env['HOME'] ?? env['USERPROFILE'];
  final root = Platform.isWindows
      ? env['LOCALAPPDATA']
      : Platform.isMacOS
      ? null
      : env['XDG_CACHE_HOME'];
  if (root != null && root.isNotEmpty) return Directory('$root/omnix/native');
  if (home == null) {
    throw StateError('Set OMNIX_NATIVE_CACHE to a writable directory.');
  }
  return Directory(
    Platform.isMacOS
        ? '$home/Library/Caches/omnix/native'
        : '$home/.cache/omnix/native',
  );
}

Future<void> verifyAsset(File file, String expected) async {
  final digest = await sha256.bind(file.openRead()).first;
  if (digest.toString() != expected) {
    throw StateError('Checksum mismatch for ${file.path}.');
  }
}

/// The cache is shared by build projects, never by installed user profiles.
/// A mirror is authoritative. A missing mirror file must not trigger a request.
Future<File> acquireAsset({
  required Uri url,
  required String digest,
  required String name,
  Directory? mirror,
  Directory? cache,
  bool offline = false,
  Duration retryDelay = const Duration(seconds: 1),
}) async {
  if (!RegExp(r'^[0-9a-f]{64}$').hasMatch(digest) ||
      !RegExp(r'^[A-Za-z0-9_][A-Za-z0-9_.-]*$').hasMatch(name)) {
    throw FormatException('Invalid native asset pin for $name');
  }
  if (mirror != null) {
    final source = File.fromUri(mirror.uri.resolve(url.pathSegments.last));
    await verifyAsset(source, digest);
    return source;
  }
  final file = File.fromUri(
    (cache ?? _cacheRoot()).uri.resolve('$digest/$name'),
  );
  if (await file.exists()) {
    await verifyAsset(file, digest);
    return file;
  }
  if (offline || Platform.environment['OMNIX_OFFLINE'] == '1') {
    throw StateError('Offline build needs $name in ${file.parent.path}.');
  }
  if (url.scheme != 'https' &&
      !(url.scheme == 'http' && url.host == '127.0.0.1')) {
    throw ArgumentError('Expected an HTTPS artifact URL.');
  }
  await file.parent.create(recursive: true);
  final temporary = await file.parent.createTemp('incoming-');
  try {
    final part = File.fromUri(temporary.uri.resolve(name));
    for (var attempt = 1; ; attempt++) {
      try {
        await _download(url, part);
        break;
      } on Exception catch (error) {
        if (attempt >= 3 ||
            (error is! IOException && error is! TimeoutException) ||
            error is FileSystemException) {
          rethrow;
        }
        await Future<void>.delayed(retryDelay * attempt);
      }
    }
    await verifyAsset(part, digest);
    try {
      await part.rename(file.path);
    } on FileSystemException {
      // Another builder may have completed the same content-addressed file.
      if (!await file.exists()) rethrow;
      await verifyAsset(file, digest);
    }
    return file;
  } finally {
    await temporary.delete(recursive: true);
  }
}

Future<void> _download(Uri url, File file) async {
  const timeout = Duration(seconds: 60);
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 30);
  try {
    final request = await client.getUrl(url).timeout(timeout);
    final response = await request.close().timeout(timeout);
    final status = response.statusCode;
    if (status != HttpStatus.ok) {
      final message = 'HTTP $status downloading ${url.pathSegments.last}';
      if (status == 408 || status == 429 || status >= 500) {
        throw HttpException(message);
      }
      throw StateError(message);
    }
    await response
        .timeout(timeout)
        .pipe(file.openWrite())
        .timeout(const Duration(minutes: 10));
  } finally {
    client.close(force: true);
  }
}
