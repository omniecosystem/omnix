// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import 'dart:convert';
import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:omnix_nexus/omnix_nexus.dart';
import 'package:omnix_nexus/src/rust/frb_generated.dart' show RustLib;
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

void main() {
  final dll = Platform.environment['OMNIX_MATTER_HOST_DLL'];
  final node = Platform.environment['OMNIX_TEST_NODE'];
  final enabled = Platform.isWindows && dll != null && node != null;

  group(
    'Windows paired inventory through the native bridge',
    () {
      late Directory temporary;
      late Directory bundle;
      late Directory storage;
      late File script;

      setUpAll(() async {
        await RustLib.init(externalLibrary: ExternalLibrary.open(dll!));
        temporary = await Directory.systemTemp.createTemp(
          'omnix-inventory-test-',
        );
        bundle = await Directory(p.join(temporary.path, 'bundle')).create();
        storage = await Directory(
          p.join(temporary.path, 'mock-fabric'),
        ).create();
        await File(node!).copy(p.join(bundle.path, 'node.exe'));
        await File(
          p.join(storage.path, 'mock-only'),
        ).writeAsString('No credentials');
        script = File(p.join(bundle.path, 'live_controller.mjs'));
      });

      tearDownAll(() async {
        RustLib.dispose();
        await temporary.delete(recursive: true);
      });

      Future<void> inventory(List<String> nodes) => script
          .writeAsString('''
import { createInterface } from 'node:readline';
if (process.argv[2] !== '--inventory') throw Error('Wrong mode');
console.log(JSON.stringify({version:1,id:0,kind:'inventory',nodes:${jsonEncode(nodes)}}));
for await (const line of createInterface({input:process.stdin})) {
  const request = JSON.parse(line);
  if (request.op !== 'shutdown' || request.id !== 1) throw Error('Wrong request');
  console.log(JSON.stringify({version:1,id:1,kind:'released'}));
  break;
}
process.stdin.destroy();
''')
          .then((_) {});

      Future<List<BigInt>> read() => OmnixMatterHost.listWindowsPairedNodes(
        bundle: bundle.path,
        storage: storage.path,
      );

      test(
        'preserves unsigned IDs, sorts and returns an immutable result',
        () async {
          final maximum = BigInt.parse('18446744004990074879');
          await inventory([maximum.toString(), '123', '2']);
          final nodes = await read();
          expect(nodes, [BigInt.two, BigInt.from(123), maximum]);
          expect(() => nodes.add(BigInt.one), throwsUnsupportedError);
          expect(
            await read(),
            nodes,
          ); // A successful call releases the fabric lease.
        },
      );

      test(
        'rejects malformed inventory and releases its process and lease',
        () async {
          await inventory(['1', '1']);
          await expectLater(
            read(),
            throwsA(
              isA<StateError>().having(
                (error) => error.message,
                'message',
                contains('InvalidReply'),
              ),
            ),
          );
          await inventory(['2']);
          expect(await read(), [BigInt.two]);
        },
      );

      test(
        'a valid empty catalogue remains distinguishable from a failure',
        () async {
          await inventory([]);
          expect(await read(), isEmpty);
        },
      );
      test(
        'Android queries reject unsupported builds instead of falling back',
        () async {
          await expectLater(
            OmnixMatterHost.listAndroidPairedNodes(),
            throwsA(
              isA<StateError>().having(
                (error) => error.message,
                'message',
                contains('explicit matter-android'),
              ),
            ),
          );
          await expectLater(
            OmnixMatterHost.androidOnOffEndpoints(nodeId: BigInt.from(123)),
            throwsA(
              isA<StateError>().having(
                (error) => error.message,
                'message',
                contains('explicit matter-android'),
              ),
            ),
          );
          await expectLater(
            OmnixMatterHost.androidOnOffEndpoints(nodeId: BigInt.zero),
            throwsArgumentError,
          );
        },
      );
    },
    skip: enabled
        ? false
        : 'Requires an explicit matter-process DLL and verified test Node runtime.',
  );
}
