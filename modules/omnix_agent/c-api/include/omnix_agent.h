#ifndef OMNIX_AGENT_H
#define OMNIX_AGENT_H

#include <omnix_core.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifndef OMNIX_CORE_ENABLE_LEGACY_KNOWLEDGE_AGENT
/* Return authorized UTF-8 evidence only. Keep the bytes valid until the next
 * retrieval callback or until the call returns. Zero length means no evidence.
 * Return false on retrieval failure. */
typedef bool (*OmnixKnowledgeCallback)(void *user, const uint8_t *query, size_t size,
                                      const uint8_t **evidence, size_t *evidence_size);

/* Run a blocking turn with a read-only retrieval callback. Use model and
 * cancellation handles from the same Agent library. The final callback
 * receives the completed answer separately from streamed deltas. */
int32_t omnix_knowledge_agent_run(OmnixModel *model, const char *system_prompt,
    const char *question, uint32_t output_tokens, const OmnixCancellation *cancel,
    OmnixKnowledgeCallback retrieve, OmnixTextCallback delta, OmnixTextCallback final_answer,
    void *user, char **error);
#endif

#ifdef __cplusplus
}
#endif
#endif
