#include "omnix_storage.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void verify(int condition, const char *operation, char *error) {
    if (!condition) {
        fprintf(stderr, "%s failed: %s\n", operation, error ? error : "unexpected result");
        omnix_storage_error_free(error);
        exit(1);
    }
}

static void inspect(void *user, const uint8_t *json, size_t size) {
    const char *expected = user;
    const size_t length = strlen(expected);
    for (size_t offset = 0; offset + length <= size; ++offset) {
        if (memcmp(json + offset, expected, length) == 0) return;
    }
    verify(0, "Inspect JSON", NULL);
}

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "Usage: smoke <absolute path to a new SQLite file>\n");
        return 2;
    }
    char *error = NULL;
    OmnixStorage *store = omnix_storage_open(argv[1], &error);
    verify(store != NULL, "Open", error);
    const char *json = "{\"schemaVersion\":1,\"record\":{\"id\":\"c-smoke\","
        "\"updatedAt\":\"2026-11-27T00:00:00Z\"},\"messages\":[{\"text\":\"local history\"}]}";
    int status = omnix_storage_write(store, json, &error);
    verify(status == OMNIX_STORAGE_OK, "Write", error);
    status = omnix_storage_close(store, &error);
    verify(status == OMNIX_STORAGE_OK, "Close", error);
    store = omnix_storage_open(argv[1], &error);
    verify(store != NULL, "Reopen", error);
    status = omnix_storage_records(store, inspect, "c-smoke", &error);
    verify(status == OMNIX_STORAGE_OK, "List", error);
    status = omnix_storage_read(store, "c-smoke", inspect, "local history", &error);
    verify(status == OMNIX_STORAGE_OK, "Read", error);
    status = omnix_storage_delete(store, "c-smoke", &error);
    verify(status == OMNIX_STORAGE_OK, "Delete", error);
    status = omnix_storage_read(store, "c-smoke", inspect, "local history", &error);
    verify(status == OMNIX_STORAGE_NOT_FOUND, "Read absent record", error);
    status = omnix_storage_close(store, &error);
    verify(status == OMNIX_STORAGE_OK, "Close", error);
    puts("Storage C ABI save, reopen, list, read and remove verified.");
    return 0;
}
