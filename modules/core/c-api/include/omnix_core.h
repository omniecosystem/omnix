#ifndef OMNIX_CORE_H
#define OMNIX_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OmnixModel OmnixModel;
typedef struct OmnixModelPool OmnixModelPool;
typedef struct OmnixConversation OmnixConversation;
typedef struct OmnixCancellation OmnixCancellation;

typedef struct {
    uint32_t kind;
    const uint8_t *data;
    size_t size;
} OmnixPart;

typedef struct {
    float temperature;
    uint32_t top_k;
    float top_p;
    uint32_t seed;
} OmnixSampling;

enum { OMNIX_TEXT = 0, OMNIX_IMAGE = 1, OMNIX_AUDIO = 2 };
enum { OMNIX_COMPLETED = 0, OMNIX_CANCELLED = 1, OMNIX_ERROR = -1 };

#ifdef OMNIX_CORE_ENABLE_EMBEDDINGS
/* Use a trusted immutable EmbeddingGemma 2
 * file matching the chosen mode. Exclusive blocking calls. Release profile
 * IDs and error strings with omnix_string_free. Handles are nullable on error. */
typedef struct OmnixEncoder OmnixEncoder;
enum { OMNIX_RETRIEVAL_QUERY = 0, OMNIX_RETRIEVAL_DOCUMENT = 1 };
/* Tensor models require litertlm-embeddings and a matching tokenizer.
 * Set legacy_gecko for Gecko retrieval, otherwise Gemma retrieval is used. */
OmnixEncoder *omnix_tensor_encoder_open(const char *model, const char *tokenizer,
                                        bool legacy_gecko, char **error);
size_t omnix_encoder_sequence_length(const OmnixEncoder *encoder);
/* EmbeddingGemma 2 requires litertlm-embedding-engine. */
OmnixEncoder *omnix_encoder_open(const char *path, bool multimodal, char **error);
char *omnix_encoder_profile(const OmnixEncoder *encoder, size_t *dimension, char **error);
/* The ordered parts encode one item. Capacity counts floats. On success (0)
 * exactly dimension floats are written. On failure (-1) output is untouched. */
int32_t omnix_encoder_embed(OmnixEncoder *encoder, uint32_t task, const OmnixPart *parts,
                            size_t count, float *output, size_t capacity, char **error);
void omnix_encoder_close(OmnixEncoder *encoder);
#endif

#ifdef OMNIX_CORE_ENABLE_MODEL_INSTALLATION
/* Requires the model-installation build feature. Blocking calls with borrowed
 * UTF-8 arguments. Use an absolute private root. A spec is JSON with filename,
 * sha256, bytes and role (chat or embedding). Free each non-NULL returned
 * string and error with omnix_string_free. Failure returns NULL.
 * Progress is synchronous on the caller. Only omnix_cancel may be called
 * concurrently on the same operation. Keep all inputs alive until return. */
enum { OMNIX_TRANSFERRING = 0, OMNIX_VERIFYING = 1 };
typedef void (*OmnixProgressCallback)(void *user, uint32_t phase, uint64_t received, uint64_t total);
/* Import an absolute file path with network=false and token=NULL, or download
 * an HTTPS URL with network=true and an optional bearer token. Returns a path. */
char *omnix_install_model(const char *root, const char *spec, const char *source,
                          bool network, const char *token, const OmnixCancellation *cancel,
                          OmnixProgressCallback progress, void *user, char **error);
/* Register a trusted immutable file in place. Returns its verified path. */
char *omnix_adopt_model(const char *root, const char *spec, const char *source,
                        const OmnixCancellation *cancel, char **error);
/* Reserve a staging path for an external scheduler. Returns JSON {id,spec,path}.
 * Use the same host label to list pending records. NULL selects the default
 * scheduler. Labels partition discovery within one host-owned store. */
char *omnix_reserve_transfer(const char *root, const char *spec, const char *host, char **error);
char *omnix_pending_transfers(const char *root, const char *host, char **error);
/* After the writer closes the file, verify and publish it. Returns the final path. */
char *omnix_complete_transfer(const char *root, const char *id, const OmnixCancellation *cancel,
                              char **error);
/* Same activation, returning the persisted {spec, path} JSON instead of just the path. */
char *omnix_complete_transfer_record(const char *root, const char *id, const OmnixCancellation *cancel,
                                     char **error);
/* Check root and artifact metadata without I/O. Returns 0 on success, -1 on error. */
int32_t omnix_validate_installation(const char *root, const char *spec, char **error);
/* JSON array of {spec, path} records. */
char *omnix_list_models(const char *root, char **error);
/* Release model handles first. Returns JSON null for a managed copy, or a JSON
 * string containing the preserved external path for an adopted file. */
char *omnix_remove_model(const char *root, const char *spec, char **error);
#endif

/* Preview C ABI. Strings are UTF-8. On error, release *error with omnix_string_free.
 * Model and conversation operations require exclusive access. Conversations can outlive
 * their model handle. The blocking send owns no caller memory after returning.
 * The callback runs on a runtime thread. Its bytes are borrowed for the call.
 * Return false to cancel. Only cancellation may be called concurrently with send.
 */
enum { OMNIX_EVENT_TEXT = 0, OMNIX_EVENT_REASONING = 1, OMNIX_EVENT_PROGRESS = 2 };
typedef bool (*OmnixEventCallback)(void *user, uint32_t kind, const uint8_t *data, size_t size);
typedef bool (*OmnixTextCallback)(void *user, const uint8_t *text, size_t size);
#ifdef OMNIX_CORE_ENABLE_LEGACY_KNOWLEDGE_AGENT
/* Return authorized UTF-8 evidence only. The bytes must remain valid until
 * the next retrieval callback or until the blocking call returns.
 * A zero length means no evidence. A false return reports retrieval failure. */
typedef bool (*OmnixKnowledgeCallback)(void *user, const uint8_t *query, size_t size,
                                      const uint8_t **evidence, size_t *evidence_size);
#endif

/* Pass an absolute model path. The container header selects a compiled runtime.
 * GGUF v3 requires the optional Windows llama.cpp build, NULL cache_dir and text only.
 * A recognized header does not guarantee the model can be loaded. */
OmnixModel *omnix_model_open(const char *path, const char *cache_dir, uint32_t context_tokens,
                            bool images, bool audio, char **error);
/* Optional host-owned pool. Matching opens return separate model handles
 * sharing one engine. Count reports live engines or SIZE_MAX on error.
 * Close each model handle once. Close the pool after all pool calls return.
 * Existing model and conversation handles remain valid after pool close. */
OmnixModelPool *omnix_model_pool_new(void);
OmnixModel *omnix_model_pool_open(const OmnixModelPool *pool, const char *path, const char *cache_dir,
                                  uint32_t context_tokens, bool images, bool audio, char **error);
/* NULL pool opens an independent engine. NULL library selects the bundled
 * runtime. An override must be an absolute path to a host-verified LiteRT-LM
 * library with trusted dependencies and the pinned ABI. Never accept a path
 * from untrusted model metadata. */
OmnixModel *omnix_model_open_configured(const OmnixModelPool *pool, const char *library,
    const char *path, const char *cache_dir, uint32_t context_tokens, bool images, bool audio, char **error);
size_t omnix_model_pool_count(const OmnixModelPool *pool, char **error);
void omnix_model_pool_close(OmnixModelPool *pool);
/* Owned UTF-8 provider ID for this loaded model. NULL on error.
 * Free the returned string with omnix_string_free. */
char *omnix_model_provider_id(const OmnixModel *model, char **error);
void omnix_model_close(OmnixModel *model);
OmnixConversation *omnix_conversation_open(OmnixModel *model, const char *system_prompt,
                                           uint32_t output_tokens, char **error);
/* NULL sampling preserves the provider defaults. The options are copied. */
OmnixConversation *omnix_conversation_open_with_sampling(OmnixModel *model, const char *system_prompt,
    uint32_t output_tokens, const OmnixSampling *sampling, char **error);
/* Between turns only. Export returns owned UTF-8 JSON or NULL on failure.
 * Free it with omnix_string_free. Restore into a fresh conversation with
 * the original system prompt. Use trusted snapshots only. Thinking override:
 * -1 keeps the session setting (required for v3), 0 disables, 1 enables.
 * Restore, reconfigure and set_thinking return 0 on success, -1 on error.
 * A NULL sampler selects provider defaults. */
char *omnix_conversation_export(OmnixConversation *conversation, char **error);
int32_t omnix_conversation_restore(OmnixConversation *conversation, const char *document,
                                   int32_t thinking, char **error);
int32_t omnix_conversation_reconfigure(OmnixConversation *conversation, uint32_t output_tokens,
                                       const OmnixSampling *sampling, char **error);
int32_t omnix_conversation_set_thinking(OmnixConversation *conversation, bool enabled, char **error);
void omnix_conversation_close(OmnixConversation *conversation);
OmnixCancellation *omnix_cancellation_new(void);
void omnix_cancel(const OmnixCancellation *cancel);
void omnix_cancellation_free(OmnixCancellation *cancel);
int32_t omnix_conversation_send(OmnixConversation *conversation, const OmnixPart *parts,
                                size_t count, const OmnixCancellation *cancel,
                                OmnixTextCallback callback, void *user, char **error);
/* Same blocking operation and lifetimes, but calls callback synchronously on
 * the calling thread. Use from a worker when the host requires thread affinity.
 * Do not re-enter this conversation from the callback. */
int32_t omnix_conversation_send_on_caller(OmnixConversation *conversation, const OmnixPart *parts,
                                size_t count, const OmnixCancellation *cancel,
                                OmnixTextCallback callback, void *user, char **error);
/* Same caller-thread contract. Progress data is a UTF-8 phase name:
 * summarizingContext, restoringContext or resumingResponse. */
int32_t omnix_conversation_send_events_on_caller(OmnixConversation *conversation, const OmnixPart *parts,
                                size_t count, const OmnixCancellation *cancel,
                                OmnixEventCallback callback, void *user, char **error);
#ifdef OMNIX_CORE_ENABLE_LEGACY_KNOWLEDGE_AGENT
/* One turn with only the read-only Knowledge tool. The host authorizes all
 * retrieval. The final callback receives the completed answer separately. */
int32_t omnix_knowledge_agent_run(OmnixModel *model, const char *system_prompt,
    const char *question, uint32_t output_tokens, const OmnixCancellation *cancel,
    OmnixKnowledgeCallback retrieve, OmnixTextCallback delta, OmnixTextCallback final_answer,
    void *user, char **error);
#endif
enum {
    OMNIX_NO_ERROR = 0, OMNIX_INVALID_REQUEST = 1, OMNIX_INVALID_MODEL_PATH = 2,
    OMNIX_INVALID_PROVIDER = 3, OMNIX_DUPLICATE_PROVIDER = 4,
    OMNIX_NO_COMPATIBLE_PROVIDER = 5, OMNIX_PREFERRED_PROVIDER_UNAVAILABLE = 6,
    OMNIX_BACKEND_FAILURE = 7
};
/* Pass the original error pointer before freeing it. NULL returns zero.
 * A copied message is not an error handle. */
uint32_t omnix_error_code(const char *error);
void omnix_string_free(char *string);

#ifdef __cplusplus
}
#endif
#endif
