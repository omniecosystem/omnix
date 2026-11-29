#ifndef OMNIX_WORKFLOW_H
#define OMNIX_WORKFLOW_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OmnixWorkflow OmnixWorkflow;
typedef struct OmnixWorkflowStop OmnixWorkflowStop;
enum { OMNIX_WORKFLOW_SUCCESS = 0, OMNIX_WORKFLOW_FAILED = 1, OMNIX_WORKFLOW_INTERRUPTED = 2 };

/* Inputs are NUL-terminated UTF-8 unless a byte count is supplied. Serialize
 * calls on each workflow handle. An open handle owns its SQLite journal.
 * Execute on the calling thread. During dispatch, only stop-token operations
 * are safe to call. Copy any data needed after dispatch. Use reply exactly
 * once before returning SUCCESS or FAILED. Missing or invalid replies are
 * treated as interrupted effects and go through normal recovery. */
typedef int32_t (*OmnixWorkflowReply)(void *result, const uint8_t *json, size_t size);
typedef int32_t (*OmnixWorkflowDispatch)(void *context, const char *workflow,
    const char *invocation_json, const OmnixWorkflowStop *stop,
    OmnixWorkflowReply reply, void *result);

OmnixWorkflow *omnix_workflow_open(const char *database_path, const char *definition_json, char **error);
void omnix_workflow_close(OmnixWorkflow *workflow);
char *omnix_workflow_snapshot(OmnixWorkflow *workflow, char **error);
int32_t omnix_workflow_recover(OmnixWorkflow *workflow, char **error);
int32_t omnix_workflow_cancel(OmnixWorkflow *workflow, char **error);
int32_t omnix_workflow_reconcile(OmnixWorkflow *workflow, const char *step_id,
    int32_t status, const char *result_json, char **error);
/* Returns 1 when a step was handled, 0 when inactive, and -1 on error.
 * Inspect the snapshot for the actual outcome or reconciliation state. */
int32_t omnix_workflow_run_next(OmnixWorkflow *workflow, OmnixWorkflowDispatch execute,
    void *context, const OmnixWorkflowStop *stop, char **error);

OmnixWorkflowStop *omnix_workflow_stop_new(void);
void omnix_workflow_stop_request(const OmnixWorkflowStop *stop);
int32_t omnix_workflow_stop_requested(const OmnixWorkflowStop *stop);
void omnix_workflow_stop_free(OmnixWorkflowStop *stop);
/* Release snapshots and owned error output with this function. */
void omnix_workflow_string_free(char *value);

#ifdef __cplusplus
}
#endif
#endif
