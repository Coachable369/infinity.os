/* Private image-only libc boundary. No host files, network, microphone or shared model heaps. */
#include "engine.h"
#include "cpu.h"
#include <errno.h>
#include <fcntl.h>
#include <malloc.h>
#include <setjmp.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>
#include <dirent.h>
#include <infinity/compiler_host.h>

#define CONTROL __attribute__((section(".image_control")))
#define PREFIX_BYTES (8u * 1024u * 1024u)
#define OUTPUT_BYTES (4u * 1024u * 1024u)
#define LATENT_OFFSET (3u * 1024u * 1024u)
#define LATENT_BYTES (OUTPUT_BYTES - LATENT_OFFSET)
#define DATA_BYTES (PREFIX_BYTES - OUTPUT_BYTES)
static struct {
    const unsigned char *model;
    size_t model_size;
    unsigned char *arena;
    size_t arena_size, heap_used, output_size, pristine_size;
    uint64_t (*clock)(void);
    atomic_uint stage, step, error, cancelled, executing;
    atomic_uint_fast64_t id, peak;
    uint64_t seed, deadline, retry_after;
    uint64_t fault_pc, fault_file;
    uint32_t fault_line, fault_reason;
    atomic_uint width, height;
    char prompt[4097];
    jmp_buf escape;
    int armed;
} control CONTROL;

static struct { size_t offset; int open; } files[16];
extern unsigned char image_reset_data_start[], image_reset_data_end[];
extern unsigned char image_reset_bss_start[], image_reset_bss_end[];
extern void (*image_init_start[])(void), (*image_init_end[])(void);
char *empty_environment[] = { NULL };
char **environ = empty_environment;
void *__dso_handle;

// ------------------------=
// FUNC: erase
// DESC: Scrubs private image data without allowing the compiler to remove the writes.
// ------------------=
static void erase(void *pointer, size_t size) {
    volatile uint64_t *words = pointer;
    while (size >= 8) { *words++ = 0; size -= 8; }
    volatile unsigned char *bytes = (volatile unsigned char *)words;
    while (size--) *bytes++ = 0;
}

// ------------------------=
// FUNC: image_cpu_supported
// DESC: Checks the current worker's translation and alignment policy without changing inherited CPU state.
// ------------------=
__attribute__((noinline)) static int image_cpu_supported(void) {
#if defined(__aarch64__)
    uint64_t level, sctlr;
    __asm__ volatile("mrs %0, CurrentEL" : "=r"(level));
    if (level == 4) __asm__ volatile("mrs %0, sctlr_el1" : "=r"(sctlr));
    else if (level == 8) __asm__ volatile("mrs %0, sctlr_el2" : "=r"(sctlr));
    else return 0;
    return image_cpu_policy(level, sctlr);
#else
    return 1;
#endif
}

// ------------------------=
// FUNC: image_configure
// DESC: Registers one immutable boot model and a distinct bounded image arena before admitting work.
// ------------------=
int image_configure(const void *model, size_t model_size, void *arena, size_t arena_size,
                    uint64_t (*clock)(void)) {
    if (control.model || atomic_load(&control.stage) != IMAGE_IDLE) return IMAGE_BUSY;
    if (!model || model_size < 24 || memcmp(model, "GGUF", 4)) return IMAGE_MODEL;
    if (!arena || ((uintptr_t)arena & 4095) || arena_size < UINT64_C(8589934592) || !clock)
        return IMAGE_MEMORY;
    size_t data_size = (size_t)(image_reset_data_end - image_reset_data_start);
    if (data_size > DATA_BYTES) return IMAGE_MEMORY;
    control.model = model; control.model_size = model_size;
    control.arena = arena; control.arena_size = arena_size; control.clock = clock;
    control.pristine_size = data_size;
    memcpy(control.arena + OUTPUT_BYTES, image_reset_data_start, data_size);
    return IMAGE_OK;
}

// ------------------------=
// FUNC: image_available
// DESC: Reports actual configured native resources without implying CPU capacity or caller authority.
// ------------------=
int image_available(void) { return control.model && control.arena && control.clock; }

// ------------------------=
// FUNC: image_model_data
// DESC: Grants only a read-only view of the exact configured checkpoint to the private C++ stream adapter.
// ------------------=
const unsigned char *image_model_data(const char *path, size_t *length) {
    image_check();
    if (!path || !length || strcmp(path, "/sdxl-lightning.gguf")) return NULL;
    *length = control.model_size; return control.model;
}

// ------------------------=
// FUNC: image_prepare
// DESC: Copies a bounded request while idle and publishes it only after all immutable arguments are initialized.
// ------------------=
int image_prepare(uint64_t id, const void *prompt, size_t size, uint64_t seed,
                  uint32_t width, uint32_t height, uint64_t deadline) {
    if (!image_available()) return IMAGE_UNAVAILABLE;
    if (atomic_load_explicit(&control.stage, memory_order_acquire) != IMAGE_IDLE) return IMAGE_BUSY;
    if (!id || !prompt || !size || size > 4096 || memchr(prompt, 0, size)) return IMAGE_PROMPT;
    if (width < 256 || height < 256 || width > 1024 || height > 1024 || width % 64 || height % 64)
        return IMAGE_SIZE;
    uint64_t now = control.clock();
    if (!deadline || now >= deadline) return IMAGE_DEADLINE;
    memcpy(control.prompt, prompt, size); control.prompt[size] = 0;
    control.seed = seed; control.deadline = deadline; control.width = width; control.height = height;
    control.retry_after = now > UINT64_MAX - UINT64_C(50000000) ? UINT64_MAX : now + UINT64_C(50000000);
    control.output_size = 0; control.heap_used = 0;
    control.fault_pc = 0; control.fault_file = 0;
    control.fault_line = 0; control.fault_reason = 0;
    atomic_store(&control.id, id); atomic_store(&control.peak, 0);
    atomic_store(&control.error, IMAGE_OK); atomic_store(&control.step, 0);
    atomic_store(&control.cancelled, 0);
    atomic_store_explicit(&control.stage, IMAGE_QUEUED, memory_order_release);
    return IMAGE_OK;
}

// ------------------------=
// FUNC: image_fault
// DESC: Retains the first numeric failure origin without preserving a prompt, diagnostic text or model data.
// ------------------=
static void image_fault(unsigned reason, const char *file, unsigned line, uintptr_t pc) {
    if (control.fault_reason) return;
    uint64_t hash = 0;
    if (file) {
        const char *name = file;
        for (const char *cursor = file; *cursor; ++cursor) if (*cursor == '/' || *cursor == '\\') name = cursor + 1;
        hash = UINT64_C(14695981039346656037);
        for (; *name; ++name) { hash ^= (unsigned char)*name; hash *= UINT64_C(1099511628211); }
    }
    control.fault_pc = pc; control.fault_file = hash;
    control.fault_line = line; control.fault_reason = reason;
}

// ------------------------=
// FUNC: image_assert
// DESC: Preserves the exact failed graph assertion location before the existing contained engine-failure exit.
// ------------------=
__attribute__((noinline)) void image_assert(const char *file, unsigned line) {
    image_fault(1, file, line, (uintptr_t)__builtin_return_address(0));
    image_fail(IMAGE_ENGINE);
}

// ------------------------=
// FUNC: image_result
// DESC: Records a native bridge error return when no assertion or abort has already identified its origin.
// ------------------=
__attribute__((noinline)) int image_result(int result) {
    if (result != IMAGE_OK) image_fault(4, NULL, 0, (uintptr_t)__builtin_return_address(0));
    return result;
}

// ------------------------=
// FUNC: image_fail
// DESC: Stops only this single-thread image invocation; its worker owns reset and erasure before terminal publication.
// ------------------=
void image_fail(int code) {
    image_parallel_escape(code);
    atomic_store(&control.error, (unsigned)code);
    if (control.armed) longjmp(control.escape, 1);
    // No engine operation is permitted outside an armed worker invocation.
    __builtin_trap();
}

// ------------------------=
// FUNC: image_check
// DESC: Checks revocation and the absolute native deadline at graph nodes, reads, allocations and progress boundaries.
// ------------------=
void image_check(void) {
    if (atomic_load_explicit(&control.cancelled, memory_order_acquire)) image_fail(IMAGE_OK);
    if (control.clock && control.clock() >= control.deadline) image_fail(IMAGE_DEADLINE);
}

// ------------------------=
// FUNC: image_abort_callback
// DESC: Uses the real GGML node boundary to stop a cancelled image without continuing on partially computed tensors.
// ------------------=
_Bool image_abort_callback(void *context) { (void)context; image_check(); return 0; }

// ------------------------=
// FUNC: image_phase
// DESC: Publishes bounded genuine engine progress for nonblocking native UI polling.
// ------------------=
void image_phase(unsigned stage, unsigned step) {
    image_check();
    if (stage < IMAGE_LOADING || stage > IMAGE_DECODING) image_fail(IMAGE_ENGINE);
    atomic_store(&control.step, step > 4 ? 4 : step);
    atomic_store_explicit(&control.stage, stage, memory_order_release);
}

// ------------------------=
// FUNC: image_reset_workspace
// DESC: Erases and restores the private runtime only after its C++ entry has returned or failed into the C boundary.
// ------------------=
static void image_reset_workspace(void) {
    erase(control.arena + PREFIX_BYTES, control.heap_used);
    memset(image_reset_bss_start, 0, (size_t)(image_reset_bss_end - image_reset_bss_start));
    memcpy(image_reset_data_start, control.arena + OUTPUT_BYTES, control.pristine_size);
    control.heap_used = 0;
}

// ------------------------=
// FUNC: image_initialize_workspace
// DESC: Reconstructs private runtime globals after a reset while retaining the request's original deadline and cancellation state.
// ------------------=
static void image_initialize_workspace(void) {
    for (void (**initializer)(void) = image_init_start; initializer < image_init_end; ++initializer)
        if (*initializer) (*initializer)();
}

// ------------------------=
// FUNC: image_execute
// DESC: Runs one private CPU invocation and erases all workspace before publishing ready, cancelled or failed state.
// ------------------=
void image_execute(void) {
    unsigned expected = 0;
    if (!atomic_compare_exchange_strong(&control.executing, &expected, 1)) return;
    if (atomic_load_explicit(&control.stage, memory_order_acquire) != IMAGE_QUEUED) {
        atomic_store(&control.executing, 0); return;
    }
    image_reset_workspace();
    int result = IMAGE_ENGINE;
    control.armed = 1;
    if (setjmp(control.escape) == 0) {
        if (!image_cpu_supported()) image_fail(IMAGE_UNAVAILABLE);
        image_check();
        image_initialize_workspace();
        size_t bytes = (size_t)control.width * control.height * 3;
        size_t latent_bytes = (size_t)(control.width / 8) * (control.height / 8) * 4 * sizeof(float);
        float *latent = (float *)(control.arena + LATENT_OFFSET);
        if (bytes > LATENT_OFFSET || latent_bytes > LATENT_BYTES) image_fail(IMAGE_SIZE);
        result = image_generate_latent(control.prompt, control.seed, control.width, control.height, latent, LATENT_BYTES);
        image_check();
        if (result == IMAGE_OK) {
            // The C++ generation entry has returned and destroyed every owner.
            // Only copied latent values and this control block cross the reset.
            image_reset_workspace();
            image_check();
            image_initialize_workspace();
            result = image_decode_latent(latent, latent_bytes, control.width, control.height, control.arena, bytes);
            image_check();
        }
        if (result == IMAGE_OK) control.output_size = bytes;
    } else { result = (int)atomic_load(&control.error); }
    control.armed = 0;
    image_reset_workspace();
    erase(control.arena + LATENT_OFFSET, LATENT_BYTES);
    erase(control.prompt, sizeof(control.prompt));
    unsigned terminal;
    if (atomic_load(&control.cancelled)) { terminal = IMAGE_CANCELLED; result = IMAGE_OK; }
    else { terminal = result == IMAGE_OK ? IMAGE_READY : IMAGE_FAILED; }
    if (terminal != IMAGE_READY) { erase(control.arena, OUTPUT_BYTES); control.output_size = 0; }
    atomic_store(&control.error, (unsigned)result);
    atomic_store(&control.executing, 0);
    atomic_store_explicit(&control.stage, terminal, memory_order_release);
}

// ------------------------=
// FUNC: image_snapshot
// DESC: Reads immutable request metadata and atomic progress without entering the engine or its allocator.
// ------------------=
void image_snapshot(struct image_snapshot *out) {
    if (!out) return;
    out->stage = atomic_load_explicit(&control.stage, memory_order_acquire);
    out->id = atomic_load(&control.id); out->peak_bytes = atomic_load(&control.peak);
    out->step = atomic_load(&control.step); out->error = atomic_load(&control.error);
    out->width = control.width; out->height = control.height;
}

// ------------------------=
// FUNC: image_cancel
// DESC: Marks only the matching live request and leaves its resources owned until worker acknowledgement.
// ------------------=
int image_cancel(uint64_t id) {
    if (!id || atomic_load(&control.id) != id || atomic_load(&control.stage) == IMAGE_IDLE) return 0;
    atomic_store_explicit(&control.cancelled, 1, memory_order_release);
    return 1;
}

// ------------------------=
// FUNC: image_release
// DESC: Scrubs the at-most-three-MiB output only after the worker has retired and releases exact request identity.
// ------------------=
int image_release(uint64_t id) {
    unsigned stage = atomic_load_explicit(&control.stage, memory_order_acquire);
    if (!id || atomic_load(&control.id) != id || stage < IMAGE_READY || atomic_load(&control.executing)) return 0;
    erase(control.arena, control.output_size); control.output_size = 0;
    atomic_store(&control.id, 0); atomic_store(&control.step, 0); atomic_store(&control.error, 0);
    atomic_store_explicit(&control.stage, IMAGE_IDLE, memory_order_release);
    return 1;
}

// ------------------------=
// FUNC: image_abandon
// DESC: Rolls back an unscheduled queued request only when no worker has acquired it.
// ------------------=
int image_abandon(uint64_t id) {
    if (atomic_load(&control.id) != id || atomic_load(&control.stage) != IMAGE_QUEUED || atomic_load(&control.executing)) return 0;
    erase(control.prompt, sizeof(control.prompt)); atomic_store(&control.id, 0);
    atomic_store_explicit(&control.stage, IMAGE_IDLE, memory_order_release); return 1;
}

// ------------------------=
// FUNC: image_poll_queued
// DESC: Settles an unleased request without a worker and bounds retries while preserving its original absolute deadline.
// ------------------=
int image_poll_queued(uint64_t id) {
    /* The BSP caller must prove no worker lease was granted, including a mailbox not yet executed. */
    if (!id || atomic_load(&control.id) != id || atomic_load(&control.stage) != IMAGE_QUEUED
        || atomic_load(&control.executing)) return 2;
    uint64_t now = control.clock();
    unsigned cancelled = atomic_load_explicit(&control.cancelled, memory_order_acquire);
    if (cancelled || now >= control.deadline) {
        erase(control.prompt, sizeof(control.prompt));
        atomic_store(&control.error, cancelled ? IMAGE_OK : IMAGE_DEADLINE);
        atomic_store_explicit(&control.stage, cancelled ? IMAGE_CANCELLED : IMAGE_FAILED, memory_order_release);
        return 2;
    }
    if (now < control.retry_after) return 0;
    control.retry_after = now > UINT64_MAX - UINT64_C(50000000) ? UINT64_MAX : now + UINT64_C(50000000);
    return 1;
}

// ------------------------=
// FUNC: image_rgb
// DESC: Exposes bytes only for a matching completed uncancelled request; no in-flight partial image can escape.
// ------------------=
const unsigned char *image_rgb(uint64_t id, size_t *size) {
    if (!size || atomic_load_explicit(&control.stage, memory_order_acquire) != IMAGE_READY
        || atomic_load(&control.id) != id || atomic_load(&control.cancelled)) return NULL;
    *size = control.output_size; return control.arena;
}

// ------------------------=
// FUNC: image_diagnostic
// DESC: Exposes numeric diagnostics only after the matching worker has terminated; it never reads live engine state.
// ------------------=
int image_diagnostic(uint64_t id, struct image_diagnostic *out) {
    if (!out || !id || atomic_load_explicit(&control.stage, memory_order_acquire) < IMAGE_READY
        || atomic_load(&control.id) != id || atomic_load(&control.executing)) return 0;
    *out = (struct image_diagnostic){id, control.fault_pc, control.fault_file,
        control.fault_line, control.fault_reason};
    return 1;
}

// ------------------------=
// FUNC: _sbrk
// DESC: Grants Newlib only the remaining explicitly reserved image workspace and records its high-water mark.
// ------------------=
void *_sbrk(ptrdiff_t change) {
    image_check();
    if (change < 0 || (size_t)change > control.arena_size - PREFIX_BYTES - control.heap_used) {
        errno = ENOMEM; return (void *)-1;
    }
    void *next = control.arena + PREFIX_BYTES + control.heap_used;
    control.heap_used += (size_t)change;
    size_t used = control.heap_used + PREFIX_BYTES;
    if (used > atomic_load(&control.peak)) atomic_store(&control.peak, used);
    return next;
}

extern void *__real__malloc_r(struct _reent *, size_t);
extern void *__real__realloc_r(struct _reent *, void *, size_t);
// ------------------------=
// FUNC: __wrap__malloc_r
// DESC: Converts a bounded allocator exhaustion into a contained image failure instead of a kernel abort.
// ------------------=
void *__wrap__malloc_r(struct _reent *state, size_t size) {
    image_check(); void *result = __real__malloc_r(state, size);
    if (!result && size) image_fail(IMAGE_MEMORY); return result;
}
// ------------------------=
// FUNC: __wrap__realloc_r
// DESC: Bounds reallocations within the same private arena and stops cleanly when capacity is exhausted.
// ------------------=
void *__wrap__realloc_r(struct _reent *state, void *old, size_t size) {
    image_check(); void *result = __real__realloc_r(state, old, size);
    if (!result && size) image_fail(IMAGE_MEMORY); return result;
}
// ------------------------=
// FUNC: __wrap__calloc_r
// DESC: Rejects multiplication overflow and obtains cleared memory from the same bounded allocator.
// ------------------=
void *__wrap__calloc_r(struct _reent *state, size_t count, size_t size) {
    if (size && count > SIZE_MAX / size) image_fail(IMAGE_MEMORY);
    size_t bytes = count * size; void *out = __wrap__malloc_r(state, bytes);
    if (out) memset(out, 0, bytes); return out;
}

// ------------------------=
// FUNC: posix_memalign
// DESC: Satisfies GGML alignment exclusively from the bounded private arena and contains allocation failure.
// ------------------=
int posix_memalign(void **out, size_t alignment, size_t size) {
    if (!out || alignment < sizeof(void *) || (alignment & (alignment - 1))) return EINVAL;
    image_check();
    void *memory = memalign(alignment, size);
    if (!memory && size) image_fail(IMAGE_MEMORY);
    *out = memory; return 0;
}

// ------------------------=
// FUNC: sched_yield
// DESC: Preserves the serial engine's cancellation boundary without creating or borrowing any worker.
// ------------------=
int sched_yield(void) { image_check(); return 0; }

// ------------------------=
// FUNC: ftruncate
// DESC: Denies resizing any file from the read-only image runtime.
// ------------------=
int ftruncate(int fd, off_t length) { (void)fd; (void)length; errno = EACCES; return -1; }

// ------------------------=
// FUNC: _open
// DESC: Allows only the one immutable packaged image checkpoint and rejects every write or ambient path.
// ------------------=
int _open(const char *path, int flags, ...) {
    image_check();
    if (flags & (O_WRONLY | O_RDWR | O_CREAT | O_TRUNC) || strcmp(path, "/sdxl-lightning.gguf")) {
        errno = EACCES; return -1;
    }
    for (int fd = 3; fd < 16; ++fd) if (!files[fd].open) {
        files[fd].open = 1; files[fd].offset = 0; return fd;
    }
    errno = EMFILE; return -1;
}
// ------------------------=
// FUNC: _close
// DESC: Releases a private checkpoint cursor without changing the boot resource.
// ------------------=
int _close(int fd) { if (fd < 3 || fd >= 16 || !files[fd].open) { errno = EBADF; return -1; } files[fd].open = 0; return 0; }
// ------------------------=
// FUNC: _read
// DESC: Copies bounded checkpoint ranges and checks cancellation between chunks rather than duplicating the entire model.
// ------------------=
ssize_t _read(int fd, void *out, size_t count) {
    if (fd < 3 || fd >= 16 || !files[fd].open) { errno = EBADF; return -1; }
    if (count > control.model_size - files[fd].offset) count = control.model_size - files[fd].offset;
    size_t done = 0;
    while (done < count) {
        image_check(); size_t chunk = count - done; if (chunk > 262144) chunk = 262144;
        memcpy((unsigned char *)out + done, control.model + files[fd].offset + done, chunk); done += chunk;
    }
    files[fd].offset += count; return (ssize_t)count;
}
// ------------------------=
// FUNC: _lseek
// DESC: Rejects overflow and out-of-resource seeks before updating the private cursor.
// ------------------=
off_t _lseek(int fd, off_t offset, int origin) {
    if (fd < 3 || fd >= 16 || !files[fd].open) { errno = EBADF; return -1; }
    int64_t base = origin == SEEK_SET ? 0 : origin == SEEK_CUR ? (int64_t)files[fd].offset
        : origin == SEEK_END ? (int64_t)control.model_size : -1;
    if (base < 0 || offset < -base || offset > (int64_t)control.model_size - base) { errno = EINVAL; return -1; }
    files[fd].offset = (size_t)(base + offset); return (off_t)files[fd].offset;
}
// ------------------------=
// FUNC: _fstat
// DESC: Reports the actual immutable checkpoint extent to native C and C++ readers.
// ------------------=
int _fstat(int fd, struct stat *out) {
    if (!out || fd < 3 || fd >= 16 || !files[fd].open) { errno = EBADF; return -1; }
    memset(out, 0, sizeof(*out)); out->st_mode = S_IFREG | S_IRUSR; out->st_size = control.model_size; return 0;
}
// ------------------------=
// FUNC: _stat
// DESC: Exposes metadata for only the granted checkpoint name.
// ------------------=
int _stat(const char *path, struct stat *out) {
    int fd = _open(path, O_RDONLY); if (fd < 0) return -1;
    int result = _fstat(fd, out); _close(fd); return result;
}
// ------------------------=
// FUNC: _write
// DESC: Discards bounded private diagnostics and denies filesystem writes.
// ------------------=
ssize_t _write(int fd, const void *bytes, size_t count) { (void)bytes; if (fd == 1 || fd == 2) return (ssize_t)count; errno = EACCES; return -1; }
// ------------------------=
// FUNC: _isatty
// DESC: Identifies the engine as a noninteractive native invocation.
// ------------------=
int _isatty(int fd) { (void)fd; return 0; }
// ------------------------=
// FUNC: _getpid
// DESC: Supplies only a private non-host process marker to libc.
// ------------------=
int _getpid(void) { return 1; }
// ------------------------=
// FUNC: _kill
// DESC: Rejects native process-control authority that the image engine does not possess.
// ------------------=
int _kill(int pid, int signal) { (void)pid; (void)signal; errno = EACCES; return -1; }
// ------------------------=
// FUNC: _unlink
// DESC: Rejects filesystem deletion from image inference.
// ------------------=
int _unlink(const char *path) { (void)path; errno = EACCES; return -1; }
// ------------------------=
// FUNC: _exit
// DESC: Contains fatal library exits within the current image worker.
// ------------------=
void _exit(int code) { (void)code; image_fault(3, NULL, 0, (uintptr_t)__builtin_return_address(0)); image_fail(IMAGE_ENGINE); }
// ------------------------=
// FUNC: abort
// DESC: Contains upstream assertions without terminating or blocking the kernel.
// ------------------=
void abort(void) { image_fault(2, NULL, 0, (uintptr_t)__builtin_return_address(0)); image_fail(IMAGE_ENGINE); }
// ------------------------=
// FUNC: clock_gettime
// DESC: Reads the caller-supplied native monotonic clock without contacting firmware or a host service.
// ------------------=
int clock_gettime(clockid_t id, struct timespec *out) {
    if (!out || !control.clock || (id != CLOCK_MONOTONIC && id != CLOCK_REALTIME)) { errno = EINVAL; return -1; }
    uint64_t now = control.clock(); out->tv_sec = now / 1000000000; out->tv_nsec = now % 1000000000; return 0;
}
// ------------------------=
// FUNC: _gettimeofday
// DESC: Supplies elapsed native profiling time to the private C runtime.
// ------------------=
int _gettimeofday(struct timeval *out, void *zone) {
    (void)zone; struct timespec time; if (!out || clock_gettime(CLOCK_MONOTONIC, &time)) return -1;
    out->tv_sec = time.tv_sec; out->tv_usec = time.tv_nsec / 1000; return 0;
}
// ------------------------=
// FUNC: infinity_compiler_get_host
// DESC: Enables existing serial synchronization adapters without exposing any file, process or network provider.
// ------------------=
const InfinityCompilerHost *infinity_compiler_get_host(void) { static const InfinityCompilerHost host = {.serial_execution = 1}; return &host; }
// ------------------------=
// FUNC: opendir
// DESC: Rejects directory discovery outside the single immutable checkpoint resource.
// ------------------=
DIR *opendir(const char *path) { (void)path; errno = EACCES; return NULL; }
// ------------------------=
// FUNC: readdir
// DESC: Exposes no ambient directory entries to the private engine.
// ------------------=
struct dirent *readdir(DIR *directory) { (void)directory; errno = EBADF; return NULL; }
// ------------------------=
// FUNC: closedir
// DESC: Rejects invalid native directory handles.
// ------------------=
int closedir(DIR *directory) { (void)directory; errno = EBADF; return -1; }
// ------------------------=
// FUNC: __emutls_get_address
// DESC: Allocates per-invocation serial TLS inside the image arena, reset with the complete private image afterward.
// ------------------=
void *__emutls_get_address(void *opaque) {
    struct tls { size_t size, alignment; void *address; void *initial; } *entry = opaque;
    if (!entry->address) {
        entry->address = memalign(entry->alignment, entry->size);
        if (!entry->address) image_fail(IMAGE_MEMORY);
        if (entry->initial) memcpy(entry->address, entry->initial, entry->size);
        else memset(entry->address, 0, entry->size);
    }
    return entry->address;
}
