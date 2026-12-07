#ifndef INFINITY_IMAGE_ENGINE_H
#define INFINITY_IMAGE_ENGINE_H
#include <stddef.h>
#include <stdint.h>
#include "prompt-workspace.h"
#ifdef __cplusplus
extern "C" {
#endif
enum image_stage { IMAGE_IDLE, IMAGE_QUEUED, IMAGE_LOADING, IMAGE_ENCODING,
    IMAGE_DENOISING, IMAGE_DECODING, IMAGE_READY, IMAGE_CANCELLED, IMAGE_FAILED };
enum image_error { IMAGE_OK, IMAGE_UNAVAILABLE, IMAGE_BUSY, IMAGE_PROMPT,
    IMAGE_SIZE, IMAGE_MEMORY, IMAGE_MODEL, IMAGE_DEADLINE, IMAGE_ENGINE };
struct image_snapshot { uint64_t id, peak_bytes; uint32_t stage, step, error, width, height; };
struct image_diagnostic { uint64_t id, pc, file_hash; uint32_t line, reason; };
int image_configure(const void *, size_t, void *, size_t, uint64_t (*)(void));
typedef size_t (*image_parallel_fn)(void (*)(void *),void *);
void image_parallel_configure(image_parallel_fn);
typedef void (*image_team_task)(void *,size_t,size_t);
typedef size_t (*image_team_fn)(image_team_task,void *,size_t);
void image_team_configure(image_team_fn);
void image_team_run(image_team_task,void *,size_t);
void image_parallel_check(void);
void image_parallel_run(void (*)(void *,unsigned),void *,unsigned);
void image_parallel_escape(int);
int image_available(void);
int image_prepare(uint64_t, const void *, size_t, uint64_t, uint32_t, uint32_t, uint64_t);
void image_execute(void);
void image_snapshot(struct image_snapshot *);
int image_cancel(uint64_t);
int image_release(uint64_t);
int image_abandon(uint64_t);
/* BSP only, and only while no worker lease has accepted this id: 0 wait, 1 retry, 2 retired. */
int image_poll_queued(uint64_t);
const unsigned char *image_rgb(uint64_t, size_t *);
int image_diagnostic(uint64_t, struct image_diagnostic *);
void image_phase(unsigned, unsigned);
void image_check(void);
void image_fail(int) __attribute__((noreturn));
void image_assert(const char *, unsigned) __attribute__((noreturn));
int image_result(int);
int image_generate_latent(const char *, uint64_t, uint32_t, uint32_t, float *, size_t);
int image_capture_latent(const float *, size_t, uint32_t, uint32_t);
int image_decode_latent(const float *, size_t, uint32_t, uint32_t, unsigned char *, size_t);
int image_vae_decode(const float *, size_t, uint32_t, uint32_t, unsigned char *, size_t);
int image_model_kind(void *);
#ifdef __cplusplus
bool image_abort_callback(void *);
#else
_Bool image_abort_callback(void *);
#endif
#ifdef __cplusplus
}
#endif
#endif
