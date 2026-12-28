/* SPDX-License-Identifier: Apache-2.0 */
#include "omnix_storage.h"
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "Pass an absolute path to a test database.\n");
        return 2;
    }

    OmnixSqlite *db = NULL;
    char *error = NULL;
    char *result = NULL;
    int32_t status = omnix_sqlite_open(argv[1], 0, &db, &error);
    if (status == OMNIX_SQLITE_OK) {
        const char *query =
            "{\"sql\":\"SELECT ? AS answer\",\"query\":true,"
            "\"parameters\":[{\"type\":\"integer\",\"value\":\"42\"}]}";
        status = omnix_sqlite_request(db, "query", query, &result, &error);
    }
    if (status == OMNIX_SQLITE_OK) {
        puts(result);
        if (!strstr(result, "\"42\"")) status = OMNIX_SQLITE_INTERNAL;
    } else {
        fprintf(stderr, "Storage (%d): %s\n", (int)status, error ? error : "unknown");
    }
    omnix_sqlite_free(result);
    omnix_sqlite_free(error);
    int32_t closed = omnix_sqlite_close(db, NULL);
    return status == OMNIX_SQLITE_OK && closed == OMNIX_SQLITE_OK ? 0 : 1;
}
