#ifndef OMNIX_STORAGE_H
#define OMNIX_STORAGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Relational SQLite preview. Trusted host SQL only. Use an absolute path
 * and read_only = 0 (create/open) or 1 (existing file). Calls block.
 * Serialize all calls for each handle. Close consumes it even on failure.
 * Strings are NUL-terminated UTF-8. Provide distinct writable output slots.
 * On failure the result is NULL. error is optional. Free each returned
 * result and error exactly once with omnix_sqlite_free (NULL is allowed).
 * Operations: query, batch, read-batch, backup and memory-* graph requests.
 * See README for JSON schema. */
typedef struct OmnixSqlite OmnixSqlite;
enum { OMNIX_SQLITE_OK = 0, OMNIX_SQLITE_INTERNAL = -1, OMNIX_SQLITE_INVALID = -2,
       OMNIX_SQLITE_ROW_LIMIT = -3, OMNIX_SQLITE_DATABASE = -4, OMNIX_SQLITE_IO = -5 };
int32_t omnix_sqlite_open(const char *path, int32_t read_only, OmnixSqlite **out, char **error);
int32_t omnix_sqlite_request(OmnixSqlite *db, const char *operation, const char *payload,
                             char **out, char **error);
int32_t omnix_sqlite_close(OmnixSqlite *db, char **error);
void omnix_sqlite_free(char *text);

typedef struct OmnixStorage OmnixStorage;
enum { OMNIX_STORAGE_OK = 0, OMNIX_STORAGE_NOT_FOUND = 1, OMNIX_STORAGE_ERROR = -1 };
typedef void (*OmnixStorageVisit)(void *user, const uint8_t *json, size_t size);

/* Preview ABI for SQLite conversation snapshots. Inputs are NUL-terminated UTF-8.
 * Use an absolute database path in an existing app-private directory. Serialize
 * operations on each handle. Visits run synchronously on the caller's thread.
 * Copy the borrowed bytes before returning and do not reenter the same handle.
 * Optional error out-parameters receive an owned message on failure. Release it
 * with omnix_storage_error_free. Close consumes the handle even on error. */
OmnixStorage *omnix_storage_open(const char *database_path, char **error);
int32_t omnix_storage_close(OmnixStorage *store, char **error);
int32_t omnix_storage_write(OmnixStorage *store, const char *snapshot_json, char **error);
int32_t omnix_storage_read(OmnixStorage *store, const char *id, OmnixStorageVisit visit,
                           void *user, char **error);
int32_t omnix_storage_records(OmnixStorage *store, OmnixStorageVisit visit,
                              void *user, char **error);
int32_t omnix_storage_delete(OmnixStorage *store, const char *id, char **error);
void omnix_storage_error_free(char *error);

#ifdef __cplusplus
}
#endif
#endif
