/* Copyright 2026 The Omnix Authors
 * SPDX-License-Identifier: Apache-2.0 */
#ifndef OMNIX_VECTOR_H
#define OMNIX_VECTOR_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

/* Qdrant Edge preview. Serialize calls on each handle. The profile JSON
 * identifies the embedding space. Use an absolute, dedicated directory.
 * All strings are NUL-terminated UTF-8. Output slots must be distinct and
 * writable. Errors are optional. Free every returned string exactly once
 * with omnix_vector_free. Failure sets the result slot to NULL.
 * Close flushes and consumes the handle even on failure. */
typedef struct OmnixVector OmnixVector;
enum { OMNIX_VECTOR_OK = 0, OMNIX_VECTOR_INTERNAL = -1, OMNIX_VECTOR_OPEN_FAILED = -2,
       OMNIX_VECTOR_REQUEST_FAILED = -3, OMNIX_VECTOR_CLOSE_FAILED = -4 };
int32_t omnix_vector_open(const char *path, const char *profile, OmnixVector **out, char **error);
int32_t omnix_vector_request(OmnixVector *store, const char *operation, const char *payload,
                             char **out, char **error);
int32_t omnix_vector_close(OmnixVector *store, char **error);
void omnix_vector_free(char *text);

#ifdef __cplusplus
}
#endif
#endif
