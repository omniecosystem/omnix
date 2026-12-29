// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

import 'dart:io';

import 'package:omnix_core/omnix_core.dart';
import 'package:test/test.dart';

void main() {
  const library = String.fromEnvironment('OMNIX_CORE_FFI_LIBRARY');
  final path = Platform.environment['OMNIX_EMBEDDING_MODEL'];
  group(
    'Direct FFI embedding',
    () {
      Future<OmnixEmbeddingModel> open(String modelPath) =>
          OmnixEmbeddingModel.open(
            modelPath: modelPath,
            convention: OmnixEmbeddingConvention.embeddingGemma2,
          );
      final gecko = Platform.environment['OMNIX_GECKO_MODEL'];
      final tokenizer = Platform.environment['OMNIX_GECKO_TOKENIZER'];
      test(
        'legacy Gecko uses the tensor encoder and supplied tokenizer',
        () async {
          final model = await OmnixEmbeddingModel.open(
            modelPath: gecko!,
            tokenizerPath: tokenizer!,
            convention: OmnixEmbeddingConvention.legacyGecko,
          );
          addTearDown(model.close);
          expect(model.sequenceLength, greaterThan(0));
          expect(model.profile, isNotEmpty);
          final vector = await model.generateEmbedding(
            'Which city is in France?',
            document: false,
          );
          expect(vector.length, model.dimension);
          expect(vector.every((v) => v.isFinite), isTrue);
          expect(vector.any((v) => v != 0), isTrue);
        },
        skip: gecko == null || tokenizer == null,
      );
      test('invalid model fails startup without leaving a worker', () async {
        await expectLater(open('relative.litertlm'), throwsArgumentError);
      });
      test(
        'serializes requests, recovers from failure and drains before close',
        () async {
          final model = await open(path!);
          addTearDown(model.close);
          expect(model.profile, isNotEmpty);
          expect(model.dimension, 768);
          expect(model.sequenceLength, 8192);
          await expectLater(
            model.generateEmbedding('  ', document: false),
            throwsArgumentError,
          );
          final query = model.generateEmbedding(
            'What is the capital of France?',
            document: false,
          );
          final parts = [
            const OmnixEmbeddingInput.text('Paris is the capital of France.'),
          ];
          final answer = model.generateMultimodalEmbedding(
            parts,
            document: true,
          );
          parts.clear();
          final unrelated = model.generateEmbedding(
            'Carrots grow underground.',
            document: true,
          );
          final closing = model.close();
          expect(model.close(), same(closing));
          await expectLater(
            model.generateEmbedding('closed', document: false),
            throwsStateError,
          );
          final vector = await query;
          expect(vector, hasLength(model.dimension));
          double score(List<double> doc) => List.generate(
            vector.length,
            (i) => vector[i] * doc[i],
          ).reduce((a, b) => a + b);
          expect(score(await answer), greaterThan(score(await unrelated)));
          await closing;
        },
        skip: path == null
            ? 'Set OMNIX_EMBEDDING_MODEL to trusted local weights.'
            : false,
        timeout: const Timeout(Duration(minutes: 4)),
      );
    },
    skip: library.isEmpty ? 'Requires the direct FFI build.' : false,
  );
}
