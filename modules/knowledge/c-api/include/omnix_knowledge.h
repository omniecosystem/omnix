#ifndef OMNIX_KNOWLEDGE_H
#define OMNIX_KNOWLEDGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OmnixKnowledgeEncoder OmnixKnowledgeEncoder;
typedef struct OmnixKnowledgeIndex OmnixKnowledgeIndex;

typedef struct {
    const char *id;
    const char *document_id;
    const char *title;
    const char *location;
    const char *content;
    bool is_public;
} OmnixKnowledgeRecord;

enum {
    OMNIX_KNOWLEDGE_OK = 0,
    OMNIX_KNOWLEDGE_CANCELLED = 1,
    OMNIX_KNOWLEDGE_ERROR = -1
};

/* ABI 0.1. Strings are NUL-terminated UTF-8. location may be NULL.
 * Use exclusive access to each handle and to the on-disk index. All operations
 * block on the calling thread. Callbacks run on that same thread and must not
 * reenter the handles. Search result pointers are valid only during the callback.
 * Pass NULL for optional error output, or release an error with the free below.
 */
typedef bool (*OmnixKnowledgeHit)(void *user, const OmnixKnowledgeRecord *record, float similarity);
typedef bool (*OmnixKnowledgeStop)(void *user);

/* Trusted absolute paths to the compatible LiteRT-LM embedding runtime and model. */
OmnixKnowledgeEncoder *omnix_knowledge_encoder_open(const char *library, const char *model, char **error);
OmnixKnowledgeIndex *omnix_knowledge_index_open(OmnixKnowledgeEncoder *encoder, const char *absolute_index_path,
                                               char **error);
/* Splits text into chunks. A stop callback returning true cancels between chunks.
 * Partial writes may exist after an error or cancellation. Stage new indexes when
 * the application needs atomic publication. Flush successful changes explicitly.
 */
int32_t omnix_knowledge_index_add(OmnixKnowledgeIndex *index, OmnixKnowledgeEncoder *encoder,
                                  const OmnixKnowledgeRecord *record, OmnixKnowledgeStop stop,
                                  void *user, char **error);
/* Replaces every chunk with the same document_id and commits before returning.
 * Cancellation before commit leaves existing records intact. If interrupted
 * after commit, reopen to replay the update before searching again. */
int32_t omnix_knowledge_index_replace_document(OmnixKnowledgeIndex *index, OmnixKnowledgeEncoder *encoder,
                                                const OmnixKnowledgeRecord *document, OmnixKnowledgeStop stop,
                                                void *user, char **error);
int32_t omnix_knowledge_index_remove_document(OmnixKnowledgeIndex *index, const char *document_id, char **error);
/* false from the hit callback stops result delivery. Set public_only at the host
 * trust boundary. The threshold is cosine similarity, from -1 to 1. */
int32_t omnix_knowledge_index_search(const OmnixKnowledgeIndex *index, OmnixKnowledgeEncoder *encoder,
                                     const char *query, size_t top_k, float threshold, bool public_only,
                                     OmnixKnowledgeHit hit, void *user, char **error);
/* Removes one indexed record by the exact id reported by search. */
int32_t omnix_knowledge_index_remove(OmnixKnowledgeIndex *index, const char *id, char **error);
int32_t omnix_knowledge_index_flush(OmnixKnowledgeIndex *index, char **error);
void omnix_knowledge_index_close(OmnixKnowledgeIndex *index);
void omnix_knowledge_encoder_close(OmnixKnowledgeEncoder *encoder);
void omnix_knowledge_error_free(char *error);

#ifdef __cplusplus
}
#endif
#endif
