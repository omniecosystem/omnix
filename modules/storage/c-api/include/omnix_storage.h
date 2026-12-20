#ifndef OMNIX_STORAGE_H
#define OMNIX_STORAGE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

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
