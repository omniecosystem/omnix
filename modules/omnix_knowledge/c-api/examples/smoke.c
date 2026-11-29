#include "omnix_knowledge.h"
#include <stdio.h>
#include <string.h>

struct Stats {
    unsigned public_hits;
    unsigned private_hits;
};

static bool collect(void *user, const OmnixKnowledgeRecord *record, float score) {
    struct Stats *stats = user;
    if (score >= -1.0f && score <= 1.0f && record->location &&
        strcmp(record->location, "page 1") == 0 && strcmp(record->id, "public-demo") == 0 &&
        record->is_public && strstr(record->content, "February")) {
        ++stats->public_hits;
    } else if (strcmp(record->id, "private-demo") == 0) {
        ++stats->private_hits;
    }
    return true;
}

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "Usage: smoke EMBEDDING_RUNTIME EMBEDDING_MODEL NEW_INDEX_FOLDER\n");
        return 2;
    }
    char *error = NULL;
    int exit_code = 1;
    OmnixKnowledgeEncoder *encoder = omnix_knowledge_encoder_open(argv[1], argv[2], &error);
    OmnixKnowledgeIndex *index = NULL;
    if (!encoder) goto done;
    index = omnix_knowledge_index_open(encoder, argv[3], &error);
    if (!index) goto done;
    const OmnixKnowledgeRecord public_record = {
        "public-demo", "handover", "Copper Dock", "page 1",
        "The Copper Dock handover is due on 23 February.", true
    };
    const OmnixKnowledgeRecord private_record = {
        "private-demo", "handover-private", "Private note", NULL,
        "The private Copper Dock handover draft is due on 2 March.", false
    };
    if (omnix_knowledge_index_add(index, encoder, &public_record, NULL, NULL, &error) ||
        omnix_knowledge_index_add(index, encoder, &private_record, NULL, NULL, &error) ||
        omnix_knowledge_index_flush(index, &error)) goto done;
    omnix_knowledge_index_close(index);
    index = omnix_knowledge_index_open(encoder, argv[3], &error);
    if (!index) goto done;

    struct Stats public_only = {0}, local = {0}, removed = {0};
    const char *query = "When is the Copper Dock handover due?";
    if (omnix_knowledge_index_search(index, encoder, query, 4, 0.0f, true, collect, &public_only, &error) ||
        public_only.public_hits != 1 || public_only.private_hits ||
        omnix_knowledge_index_search(index, encoder, query, 4, 0.0f, false, collect, &local, &error) ||
        local.public_hits != 1 || local.private_hits != 1 ||
        omnix_knowledge_index_remove(index, "public-demo", &error) ||
        omnix_knowledge_index_flush(index, &error) ||
        omnix_knowledge_index_search(index, encoder, query, 4, 0.0f, false, collect, &removed, &error) ||
        removed.public_hits || removed.private_hits != 1) goto done;

    puts("C API: indexing, reopen, attributed search, visibility, and removal verified.");
    exit_code = 0;
done:
    if (exit_code) fprintf(stderr, "%s\n", error ? error : "Unexpected Knowledge result.");
    omnix_knowledge_error_free(error);
    omnix_knowledge_index_close(index);
    omnix_knowledge_encoder_close(encoder);
    return exit_code;
}
