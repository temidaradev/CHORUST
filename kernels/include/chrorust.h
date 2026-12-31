#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define CR_OK 0
#define CR_ERR_BAD_ARGS 1
#define CR_ERR_NO_DEVICE 2
#define CR_ERR_SYCL 3

#define CR_N_IMMS 5
#define CR_N_SHIFTS 9
#define CR_MAX_VECS 64
#define CR_MAX_LEN 4

typedef struct {
  int64_t imm[CR_N_IMMS];
  uint32_t shift[CR_N_SHIFTS];
} CrImmConfig;

typedef struct {
  uint32_t len;       /* 1..4 */
  uint32_t arity;     /* 1 or 2 */
  uint32_t n_vecs;    /* 1..64 */
  uint32_t max_hits;
  CrImmConfig imms;
} CrSearchParams;

typedef struct {
  uint64_t n_hits;
  uint64_t tested;    /* canonical candidates evaluated */
  double total_ms;
  double kernel_ms;
} CrSearchStats;

/* Initialize SYCL GPU device and write its name into `name`. */
int chrorust_gpu_init(char *name, size_t name_len);

/* Last error message (empty string if none). */
const char *chrorust_last_error(void);

/* Exhaustive canonical search over straight-line sequences of length `len`
 * on the SYCL GPU or host CPU thread pool. Both enumerate the exact same
 * canonical candidate set and sort returned hits by candidate ID when
 * n_hits <= max_hits. */
int chrorust_search_gpu(const CrSearchParams *params,
                        const uint64_t *xs, const uint64_t *ys, const uint64_t *want,
                        uint64_t *hits, CrSearchStats *stats);

int chrorust_search_cpu(const CrSearchParams *params,
                        const uint64_t *xs, const uint64_t *ys, const uint64_t *want,
                        uint64_t *hits, CrSearchStats *stats, uint32_t threads);

/* Evaluate one packed candidate on (x, y) on the host. */
uint64_t chrorust_run(uint64_t cand, uint32_t len, const CrImmConfig *imms, uint64_t x, uint64_t y);

/* Test one packed candidate against `n_vecs` vectors on the host.
 * Returns number of vectors passed (equals `n_vecs` iff all pass);
 * if `first_fail_idx` is non-null, writes index of first mismatch (or n_vecs). */
uint64_t chrorust_filter_batch(uint64_t cand, uint32_t len, const CrImmConfig *imms,
                               const uint64_t *xs, const uint64_t *ys, const uint64_t *want,
                               uint64_t n_vecs, uint64_t *first_fail_idx);

/* Format a packed candidate into a NUL-terminated assembly-like string. */
void chrorust_format(uint64_t cand, uint32_t len, const CrImmConfig *imms, char *buf, size_t buf_len);

#ifdef __cplusplus
}
#endif
