/* Copyright 2026 The Omnix Authors
 * SPDX-License-Identifier: Apache-2.0 */

#include "omnix_knowledge.h"
#include <stdio.h>
#include <string.h>

static const char *question = "When is the Copper Dock handover due?";
static const OmnixKnowledgeRecord updated = {
    "handover", "handover", "Copper Dock", "page 1",
    "The Copper Dock handover is due on 18 March.", true
};

struct Stats { unsigned old_chunks, current_chunks, private_hits, other_hits; };

static bool inspect(void *context, const OmnixKnowledgeRecord *record, float score) {
    struct Stats *stats = context;
    if (score < -1.0f || score > 1.0f) return false;
    if (strcmp(record->document_id, "handover") == 0) {
        if (strstr(record->content, "18 March") && record->location &&
            strcmp(record->location, "page 1") == 0 && strcmp(record->title, "Copper Dock") == 0) {
            ++stats->current_chunks;
            printf("%s / %s: %s\n", record->title, record->location, record->content);
        } else {
            ++stats->old_chunks;
        }
    } else if (strcmp(record->document_id, "internal") == 0) {
        ++stats->private_hits;
    } else {
        ++stats->other_hits;
    }
    return true;
}

static bool cancel_after_one_embedding(void *context) {
    unsigned *calls = context;
    return ++*calls > 1;
}

int main(int argc, char **argv) {
    if (argc != 5 || (strcmp(argv[4], "seed") != 0 && strcmp(argv[4], "verify") != 0)) {
        fprintf(stderr, "Usage: knowledge-demo RUNTIME MODEL ABSOLUTE_INDEX_PATH seed|verify\n");
        return 2;
    }
    char *error = NULL;
    int exit_code = 1;
    OmnixKnowledgeEncoder *encoder = omnix_knowledge_encoder_open(argv[1], argv[2], &error);
    OmnixKnowledgeIndex *index = NULL;
    if (!encoder) goto done;
    index = omnix_knowledge_index_open(encoder, argv[3], &error);
    if (!index) goto done;

    char previous[860] = "The old Copper Dock handover is due on 23 February. ";
    const char filler[] = "The old handover policy lists the February due date. ";
    size_t previous_length = strlen(previous);
    while (previous_length < 760) {
        memcpy(previous + previous_length, filler, sizeof filler);
        previous_length += sizeof filler - 1;
    }
    const OmnixKnowledgeRecord old = {
        "handover", "handover", "Copper Dock", "page 1", previous, true
    };

    if (strcmp(argv[4], "seed") == 0) {
        const OmnixKnowledgeRecord other = {
            "recipe", "recipe", "Smoothies", NULL, "Blend strawberries with yogurt.", true
        };
        const OmnixKnowledgeRecord private_note = {
            "internal", "internal", "Internal note", NULL,
            "The Copper Dock handover draft is private.", false
        };
        if (omnix_knowledge_index_replace_document(index, encoder, &old, NULL, NULL, &error) ||
            omnix_knowledge_index_replace_document(index, encoder, &other, NULL, NULL, &error) ||
            omnix_knowledge_index_replace_document(index, encoder, &private_note, NULL, NULL, &error)) goto done;
        puts("Indexed three documents. Run verify in a new process with the same index path.");
    } else {
        struct Stats before = {0}, after = {0}, top = {0}, removed = {0};
        unsigned calls = 0;
        if (omnix_knowledge_index_replace_document(index, encoder, &old, cancel_after_one_embedding,
                                                   &calls, &error) != OMNIX_KNOWLEDGE_CANCELLED ||
            omnix_knowledge_index_search(index, encoder, question, 10, -1.0f, false, inspect, &before, &error) ||
            before.old_chunks < 2 || before.private_hits != 1 ||
            omnix_knowledge_index_replace_document(index, encoder, &updated, NULL, NULL, &error) ||
            omnix_knowledge_index_search(index, encoder, question, 10, -1.0f, true, inspect, &after, &error) ||
            after.old_chunks || after.private_hits || after.current_chunks != 1 ||
            omnix_knowledge_index_search(index, encoder, question, 1, 0.0f, true, inspect, &top, &error) ||
            top.current_chunks != 1 ||
            omnix_knowledge_index_remove_document(index, "handover", &error)) goto done;
        omnix_knowledge_index_close(index);
        index = omnix_knowledge_index_open(encoder, argv[3], &error);
        if (!index || omnix_knowledge_index_search(index, encoder, question, 10, -1.0f, false,
                                                   inspect, &removed, &error) ||
            removed.current_chunks || removed.old_chunks || removed.private_hits != 1 ||
            removed.other_hits != 1) goto done;
        puts("Verified restart, cancellation, attributed retrieval, visibility, replacement, and deletion.");
    }
    exit_code = 0;
done:
    if (exit_code) fprintf(stderr, "%s\n", error ? error : "Unexpected Knowledge result.");
    omnix_knowledge_error_free(error);
    omnix_knowledge_index_close(index);
    omnix_knowledge_encoder_close(encoder);
    return exit_code;
}
