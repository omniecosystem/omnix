import 'dart:io';

import 'package:path/path.dart' as p;

/// Recognizes only this hook configuration's missing SQLite binding artifact.
Directory? sqliteTargetFromMissingBindings(
  String diagnostic, {
  required Directory temporaryDirectory,
  required String configuration,
}) {
  final match = RegExp(
    r"couldn't read `([^`]*bindgen\.rs)`",
  ).firstMatch(diagnostic);
  if (match == null) return null;
  final path = p.normalize(match[1]!);
  final temporary = temporaryDirectory.absolute.path;
  if (!p.isWithin(temporary, path)) return null;
  final parts = p.split(p.relative(path, from: temporary));
  if (parts.length != 9 ||
      !RegExp(r'^frb_native_assets_[0-9a-f]{8}$').hasMatch(parts[0]) ||
      parts[1] != configuration ||
      parts[2] != 'target' ||
      !RegExp(r'^[a-zA-Z0-9_-]+$').hasMatch(parts[3]) ||
      !const ['debug', 'release'].contains(parts[4]) ||
      parts[5] != 'build' ||
      !_sqlite(Directory(parts[6])) ||
      parts[7] != 'out' ||
      parts[8] != 'bindgen.rs') {
    return null;
  }
  return Directory(p.joinAll([temporary, ...parts.take(3)]));
}

/// Rebuilds SQLite when Cargo's successful build-script output is incomplete.
///
/// Cargo can retain a fresh fingerprint after a temporary cache loses generated
/// files. Invalidate only SQLite fingerprints, so its own build script recreates
/// the bindings. Never synthesize bindings or change application databases.
Future<T> withSqliteBuildCache<T>({
  required Directory target,
  required Future<T> Function() build,
  void Function(String message)? log,
}) async {
  if (p.basename(p.normalize(target.absolute.path)) != 'target') {
    throw ArgumentError('Expected a Cargo target directory.');
  }
  await target.create(recursive: true);
  final root = await target.resolveSymbolicLinks();
  final lock = await File(
    p.join(root, '.omnix-sqlite-build.lock'),
  ).open(mode: FileMode.append);
  var locked = false;
  try {
    await lock.lock(FileLock.blockingExclusive);
    locked = true;
    final profiles = <Directory>[];
    final roots = <Directory>[Directory(root)];
    await for (final child in Directory(root).list(followLinks: false)) {
      if (child is Directory) roots.add(child);
    }
    for (final directory in roots) {
      for (final profile in ['debug', 'release']) {
        final candidate = Directory(p.join(directory.path, profile));
        if (await _insideDirectory(root, candidate)) profiles.add(candidate);
      }
    }
    var incomplete = false;
    for (final profile in profiles) {
      final outputs = Directory(p.join(profile.path, 'build'));
      if (!await _insideDirectory(root, outputs)) continue;
      await for (final entry in outputs.list(followLinks: false)) {
        if (entry is! Directory || !_sqlite(entry)) continue;
        if (!await _insideDirectory(root, entry)) continue;
        if (await File(p.join(entry.path, 'output')).exists() &&
            !await File(p.join(entry.path, 'out', 'bindgen.rs')).exists()) {
          incomplete = true;
        }
      }
    }
    if (incomplete) {
      var invalidated = 0;
      for (final profile in profiles) {
        final fingerprints = Directory(p.join(profile.path, '.fingerprint'));
        if (!await _insideDirectory(root, fingerprints)) continue;
        await for (final entry in fingerprints.list(followLinks: false)) {
          if (entry is Directory &&
              _sqlite(entry) &&
              await _insideDirectory(root, entry)) {
            await entry.delete(recursive: true);
            invalidated++;
          }
        }
      }
      log?.call(
        '[Omnix][build] Missing generated SQLite bindings; '
        'invalidated $invalidated SQLite fingerprints for regeneration.',
      );
    }
    return await build();
  } finally {
    try {
      if (locked) await lock.unlock();
    } finally {
      await lock.close();
    }
  }
}

bool _sqlite(Directory directory) =>
    RegExp(r'^libsqlite3-sys-[0-9a-f]+$').hasMatch(p.basename(directory.path));

Future<bool> _insideDirectory(String root, Directory directory) async {
  if (await FileSystemEntity.type(directory.path, followLinks: false) !=
      FileSystemEntityType.directory) {
    return false;
  }
  return p.isWithin(root, await directory.resolveSymbolicLinks());
}
