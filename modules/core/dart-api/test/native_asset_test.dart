// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:convert';
import 'dart:io';
import 'package:crypto/crypto.dart';
import 'package:test/test.dart';

import '../tool/src/native_asset.dart';

void main() {
  late Directory cache;
  late HttpServer server;
  late Uri url;
  late int requests;
  late int status;
  final digest = sha256.convert(utf8.encode('binary')).toString();
  Future<File> get({String? pin, bool offline = false}) => acquireAsset(
    url: url,
    name: 'test.dll',
    digest: pin ?? digest,
    cache: cache,
    offline: offline,
    retryDelay: Duration.zero,
  );

  setUp(() async {
    cache = await Directory.systemTemp.createTemp('omnix-asset-');
    addTearDown(() => cache.delete(recursive: true));
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    url = Uri.parse('http://127.0.0.1:${server.port}/bridge');
    requests = 0;
    status = 200;
    server.listen((request) async {
      requests++;
      request.response.statusCode = status;
      status = 200;
      request.response.write('binary');
      await request.response.close();
    });
  });

  test(
    'a transient failure retries, then an offline build reuses the pin',
    () async {
      status = 503;
      final file = await get();
      expect(await file.readAsString(), 'binary');
      expect((await get(offline: true)).path, file.path);
      expect(requests, 2);
      await file.writeAsString('tamper');
      await expectLater(get(), throwsStateError);
      expect(requests, 2);
    },
  );

  test(
    'offline misses, wrong hashes and 404s never retry or leave a file',
    () async {
      await expectLater(get(offline: true), throwsStateError);
      expect(requests, 0);
      await expectLater(get(pin: '0' * 64), throwsStateError);
      status = 404;
      await expectLater(get(), throwsStateError);
      expect(requests, 2);
      expect(cache.listSync(recursive: true).whereType<File>(), isEmpty);
    },
  );

  test('concurrent builders return the same verified content', () async {
    final files = await Future.wait([get(), get()]);
    expect(files.first.path, files.last.path);
    expect(await files.first.readAsString(), 'binary');
  });
}
