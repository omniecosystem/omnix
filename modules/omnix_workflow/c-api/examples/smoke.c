#include "omnix_workflow.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void check(int condition, const char *operation, char *error) {
    if (condition) return;
    fprintf(stderr, "%s: %s\n", operation, error ? error : "unexpected result");
    omnix_workflow_string_free(error);
    exit(1);
}

static int32_t execute(void *context, const char *id, const char *invocation,
                      const OmnixWorkflowStop *stop, OmnixWorkflowReply reply, void *result) {
    int *visits = context;
    ++*visits;
    check(strcmp(id, "smoke") == 0 && !omnix_workflow_stop_requested(stop),
          "dispatch context", NULL);
    if (strstr(invocation, "record")) return OMNIX_WORKFLOW_INTERRUPTED;
    check(strstr(invocation, "summarize") != NULL, "second step", NULL);
    const char *response = "{\"summary\":\"done\"}";
    check(reply(result, (const uint8_t *)response, strlen(response)) == 0, "reply", NULL);
    return OMNIX_WORKFLOW_SUCCESS;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    const char *definition =
        "{\"version\":1,\"id\":\"smoke\",\"cancelled\":false,\"steps\":["
        "{\"id\":\"first\",\"executor\":\"record\",\"input\":{},"
        "\"retry\":\"RequiresReconciliation\",\"state\":\"Pending\",\"output\":null},"
        "{\"id\":\"second\",\"executor\":\"summarize\",\"input\":{},"
        "\"retry\":\"SafeToRepeat\",\"state\":\"Pending\",\"output\":null}]}";
    char *error = NULL;
    int visits = 0;
    OmnixWorkflowStop *stop = omnix_workflow_stop_new();
    OmnixWorkflow *flow = omnix_workflow_open(argv[1], definition, &error);
    check(flow != NULL, "open", error);
    int status = omnix_workflow_run_next(flow, execute, &visits, stop, &error);
    check(status == 1 && visits == 1, "dispatch and interrupt", error);
    omnix_workflow_close(flow);
    flow = omnix_workflow_open(argv[1], definition, &error);
    check(flow != NULL, "reopen", error);
    status = omnix_workflow_recover(flow, &error);
    check(status == 0, "recover", error);
    char *snapshot = omnix_workflow_snapshot(flow, &error);
    check(snapshot && strstr(snapshot, "NeedsReconciliation"), "inspect recovery", error);
    omnix_workflow_string_free(snapshot);
    status = omnix_workflow_run_next(flow, execute, &visits, stop, &error);
    check(status == -1 && visits == 1, "block replay until reconciliation", error);
    omnix_workflow_string_free(error);
    status = omnix_workflow_reconcile(flow, "first", OMNIX_WORKFLOW_SUCCESS, "null", &error);
    check(status == 0, "reconcile", error);
    status = omnix_workflow_run_next(flow, execute, &visits, stop, &error);
    check(status == 1 && visits == 2, "run remaining step", error);
    status = omnix_workflow_run_next(flow, execute, &visits, stop, &error);
    check(status == 0 && visits == 2, "completed workflow stays inactive", error);
    snapshot = omnix_workflow_snapshot(flow, &error);
    check(snapshot && strstr(snapshot, "\"summary\":\"done\""), "inspect saved reply", error);
    omnix_workflow_string_free(snapshot);
    omnix_workflow_stop_free(stop);
    omnix_workflow_close(flow);
    puts("Workflow C ABI verified dispatch, durable reopen, recovery, reconciliation and completion.");
    return 0;
}
