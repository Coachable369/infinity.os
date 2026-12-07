#include "shader.h"
#include <stddef.h>
#include <stdint.h>
extern void cpu_planar(const uint8_t *, const int8_t *, const float *,
                       const int32_t *, float *, size_t, size_t);
static uint8_t cpu_input[5120];
static int32_t cpu_bias[40];
static float cpu_output[16384];
#define A __attribute__((ms_abi))
typedef uint64_t Status;
typedef struct {
  uint32_t a;
  uint16_t b, c;
  uint8_t d[8];
} Guid;
typedef struct {
  uint64_t sig;
  uint32_t revision, size, crc, pad;
} Header;
typedef struct {
  Header h;
  void *f[44];
} Boot;
typedef struct {
  Header h;
  void *vendor;
  uint32_t revision, pad;
  void *in_handle, *in, *out_handle, *out, *err_handle, *err, *runtime;
  Boot *boot;
} System;
typedef struct Pci Pci;
typedef Status(A *Access)(Pci *, uint32_t, uint8_t, uint64_t, size_t, void *);
typedef Status(A *Config)(Pci *, uint32_t, uint64_t, size_t, void *);
struct Pci {
  void *poll[2];
  Access mem_read, mem_write, io_read, io_write;
  Config read, write;
};
typedef struct File File;
struct File {
  uint64_t rev;
  Status(A *open)(File *, File **, uint16_t *, uint64_t, uint64_t);
  Status(A *close)(File *);
  void *del;
  Status(A *read)(File *, size_t *, void *);
  Status(A *write)(File *, size_t *, void *);
};
typedef struct Fs {
  uint64_t rev;
  Status(A *open)(struct Fs *, File **);
} Fs;
static Guid pci_guid = {0x4cf5b200,
                        0x68b8,
                        0x4ca5,
                        {0x9e, 0xec, 0xb2, 0x3e, 0x3f, 0x50, 0x02, 0x9a}};
static Guid fs_guid = {0x964e5b22,
                       0x6459,
                       0x11d2,
                       {0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b}};
static uint64_t report[512];
static size_t used;
static int mmio;
static int dx;
// ------------------------=
// FUNC: memset
// DESC: Supplies freestanding bounded memory initialization.
// ------------------=
void *memset(void *p, int v, size_t n) {
  unsigned char *b = p;
  while (n--)
    *b++ = (unsigned char)v;
  return p;
}
// ------------------------=
// FUNC: reg
// DESC: Reads one indexed SVGA register through firmware PCI I/O, without
// changing display or FIFO ownership.
// ------------------=
static uint32_t reg(Pci *p, uint32_t index) {
  uint32_t v = 0xffffffff;
  if (mmio) {
    p->mem_read(p, 2, 0, index * 4, 1, &v);
    return v;
  }
  if (p->io_write(p, 2, 0, 0, 1, &index) || p->io_read(p, 2, 0, 1, 1, &v))
    return 0xffffffff;
  return v;
}
// ------------------------=
// FUNC: cap
// DESC: Selects and reads one capability; it does not submit GPU work.
// ------------------=
static uint32_t cap(Pci *p, uint32_t index) {
  uint32_t r = 52, v = 0xffffffff;
  if (mmio) {
    if (p->mem_write(p, 2, 0, r * 4, 1, &index) ||
        p->mem_read(p, 2, 0, r * 4, 1, &v))
      return 0xffffffff;
    return v;
  }
  if (p->io_write(p, 2, 0, 0, 1, &r) || p->io_write(p, 2, 0, 1, 1, &index) ||
      p->io_read(p, 2, 0, 1, 1, &v))
    return 0xffffffff;
  return v;
}
typedef struct {
  volatile uint32_t status, error;
  uint64_t id;
  uint32_t flags, length;
  uint64_t ptr;
  uint32_t offset, context, zero[6];
} CB;
// ------------------------=
// FUNC: setreg
// DESC: Writes a checked device register through the firmware PCI interface.
// ------------------=
static Status setreg(Pci *p, uint32_t index, uint32_t value) {
  return p->mem_write(p, 2, 0, index * 4, 1, &value);
}
// ------------------------=
// FUNC: submit
// DESC: Submits a page-bounded device command and waits at most ten seconds for
// its typed completion.
// ------------------=
static uint32_t submit(Pci *p, Boot *b, CB *h, uint32_t context,
                       uint32_t bytes) {
  Status(A * stall)(size_t) = (void *)b->f[28];
  h->status = 0;
  h->error = 0;
  h->flags = 1 | (dx ? 2 : 0);
  h->context = 0;
  h->length = bytes;
  h->ptr = (uint64_t)h + 64;
  __asm__ volatile("dsb sy" ::: "memory");
  if (setreg(p, 49, (uint64_t)h >> 32) ||
      setreg(p, 48, (uint32_t)(uint64_t)h | context))
    return 0xffffffff;
  for (unsigned n = 0; n < 200000 && !h->status; n++) {
    stall(50);
    __asm__ volatile("dsb sy" ::: "memory");
  }
  report[used++] = h->status;
  report[used++] = h->error;
  return h->status;
}
// ------------------------=
// FUNC: page
// DESC: Allocates zeroed firmware-owned pages, returning zero on allocation
// failure.
// ------------------=
static uint64_t page(Boot *b, size_t n) {
  Status(A * alloc)(uint32_t, uint32_t, size_t, uint64_t *) = (void *)b->f[2];
  uint64_t pa = 0;
  if (alloc(0, 4, n, &pa))
    return 0;
  memset((void *)pa, 0, n * 4096);
  return pa;
}
// ------------------------=
// FUNC: command
// DESC: Sends one bounded typed SVGA3D command and records the precise failing
// stage.
// ------------------=
static int command(Pci *p, Boot *b, CB *h, uint32_t id, const uint32_t *words,
                   size_t n) {
  if (n > 100)
    return 0;
  uint32_t *c = (void *)((uint64_t)h + 64);
  c[0] = id;
  c[1] = n * 4;
  for (size_t i = 0; i < n; i++)
    c[i + 2] = words[i];
  report[used++] = id;
  return submit(p, b, h, 0, (n + 2) * 4) == 1;
}
// ------------------------=
// FUNC: table
// DESC: Registers one page of guest object descriptors with no preexisting
// valid entries.
// ------------------=
static int table(Pci *p, Boot *b, CB *h, uint32_t type) {
  uint64_t pa = page(b, 1);
  if (!pa)
    return 0;
  uint64_t ppn = pa >> 12;
  uint32_t w[] = {type, (uint32_t)ppn, (uint32_t)(ppn >> 32), 4096, 0, 4};
  return command(p, b, h, 1115, w, 6);
}
// ------------------------=
// FUNC: mob
// DESC: Binds a bounded physical backing allocation using a single-level page
// table when needed.
// ------------------=
static int mob(Pci *p, Boot *b, CB *h, uint32_t id, uint64_t pa,
               uint32_t bytes) {
  if (!pa || !bytes || bytes > 33554432)
    return 0;
  uint32_t depth = 4;
  if (bytes > 4096) {
    unsigned pages = (bytes + 4095) / 4096;
    uint64_t pt = page(b, (pages + 511) / 512);
    if (!pt)
      return 0;
    uint64_t *a = (void *)pt;
    for (unsigned i = 0; i < pages; i++)
      a[i] = (pa >> 12) + i;
    pa = pt;
    depth = 5;
    if (pages > 512) {
      uint64_t root = page(b, 1);
      if (!root)
        return 0;
      uint64_t *r = (void *)root;
      for (unsigned i = 0; i < (pages + 511) / 512; i++)
        r[i] = (pt >> 12) + i;
      pa = root;
      depth = 6;
    }
  }
  uint64_t ppn = pa >> 12;
  uint32_t w[] = {id, depth, (uint32_t)ppn, (uint32_t)(ppn >> 32), bytes};
  return command(p, b, h, 1135, w, 5);
}
// ------------------------=
// FUNC: compute
// DESC: Runs a minimal native compute shader and verifies actual buffer
// readback, not advertised capabilities.
// ------------------=
static void compute(Pci *p, Boot *b, CB *h) {
  report[used++] = 0x434f4d5055544531;
  if (!table(p, b, h, 0) || !table(p, b, h, 1) || !table(p, b, h, 5))
    return;
  uint64_t ctx = page(b, 16), shaders = page(b, 1), views = page(b, 1),
           code = page(b, 8), out = page(b, 8192), partial = page(b, 1024),
           result = page(b, 16), reduce = page(b, 1);
  if (!mob(p, b, h, 0, ctx, 65536) || !mob(p, b, h, 1, shaders, 4096) ||
      !mob(p, b, h, 2, views, 4096) || !mob(p, b, h, 3, code, 32768) ||
      !mob(p, b, h, 4, out, 33554432) || !mob(p, b, h, 5, partial, 4194304) ||
      !mob(p, b, h, 6, result, 65536) || !mob(p, b, h, 7, reduce, 4096))
    return;

  for (unsigned i = 0; i < sizeof(pq_shader) / 4; i++)
    ((uint32_t *)code)[i] = pq_shader[i];
  for (unsigned i = 0; i < sizeof(reduce_shader) / 4; i++)
    ((uint32_t *)reduce)[i] = reduce_shader[i];
  uint8_t *bytes = (void *)out;
  for (unsigned k = 0; k < 655360; k++) {
    const uint16_t scales[] = {0x3555, 0xbc00, 0x4000, 0x3c01};
    bytes[k * 34] = scales[k % 4] & 255;
    bytes[k * 34 + 1] = scales[k % 4] >> 8;
    for (unsigned i = 0; i < 32; i++)
      bytes[k * 34 + 2 + i] = (k * 37 + i * 13) & 255;
  }
  for (unsigned i = 0; i < 5120; i++)
    bytes[22282240 + i] = (uint8_t)(i * 67 % 251 - 125);
  for (unsigned i = 0; i < 20; i++)
    ((float *)(out + 22287360))[i] =
        (float[]){0.0031f, 0.07f, 1.3f, 0.25f}[i % 4];

  uint32_t cid[] = {0};
  if (!command(p, b, h, 1143, cid, 1))
    return;
  uint32_t bind[] = {0, 0, 0};
  if (!command(p, b, h, 1145, bind, 3))
    return;
  dx = 1;
  uint32_t cot1[] = {0, 1, 10, 0}, cot2[] = {0, 2, 11, 0};
  if (!command(p, b, h, 1207, cot1, 4) || !command(p, b, h, 1207, cot2, 4))
    return;
  uint32_t surface[] = {0, 0, 18, 37, 1, 0, 0, 0, 0, 33554432, 1, 1, 1};
  if (!command(p, b, h, 1239, surface, 13))
    return;
  uint32_t surfbind[] = {0, 4};
  if (!command(p, b, h, 1099, surfbind, 2))
    return;
  uint32_t uv[] = {0, 0, 75, 1, 0, 8388608, 1, 0, 0};
  if (!command(p, b, h, 1245, uv, 9))
    return;
  uint32_t update[] = {0};
  if (!command(p, b, h, 1102, update, 1))
    return;
  uint32_t s1[] = {1, 0, 18, 37, 1, 0, 0, 0, 0, 4194304, 1, 1, 1},
           s2[] = {2, 0, 18, 37, 1, 0, 0, 0, 0, 65536, 1, 1, 1};
  uint32_t b1[] = {1, 5}, b2[] = {2, 6},
           u1[] = {1, 1, 75, 1, 0, 1048576, 1, 0, 0},
           u2[] = {2, 2, 75, 1, 0, 16384, 1, 0, 0};
  if (!command(p, b, h, 1239, s1, 13) || !command(p, b, h, 1239, s2, 13) ||
      !command(p, b, h, 1099, b1, 2) || !command(p, b, h, 1099, b2, 2) ||
      !command(p, b, h, 1245, u1, 9) || !command(p, b, h, 1245, u2, 9))
    return;
  uint32_t csuv[] = {0, 0, 1, 2};
  if (!command(p, b, h, 1268, csuv, 4))
    return;
  uint32_t rd[] = {1, 6, sizeof(reduce_shader)}, rb[] = {0, 1, 7, 0};
  if (!command(p, b, h, 1201, rd, 3) || !command(p, b, h, 1203, rb, 4))
    return;
  uint32_t def[] = {0, 6, sizeof(pq_shader)};
  if (!command(p, b, h, 1201, def, 3))
    return;
  uint32_t sb[] = {0, 0, 3, 0};
  if (!command(p, b, h, 1203, sb, 4))
    return;
  uint32_t set[] = {0, 6};
  if (!command(p, b, h, 1150, set, 2))
    return;
  uint64_t start, end, freq;
  __asm__ volatile("mrs %0,cntfrq_el0" : "=r"(freq));
  report[used++] = 0x42415443484d4154;
  report[used++] = freq;
  for (unsigned repeat = 0; repeat < 11; repeat++) {
    uint32_t batch[] = {1150, 8, 0,    6,  1253, 12, 10240, 1,    1, 1150, 8,
                        1,    6, 1253, 12, 256,  1,  1,     1183, 8, 2,    0};
    uint32_t *c = (void *)((uint64_t)h + 64);
    for (unsigned i = 0; i < sizeof(batch) / 4; i++)
      c[i] = batch[i];
    __asm__ volatile("mrs %0,cntvct_el0" : "=r"(start));
    uint32_t status = submit(p, b, h, 0, sizeof(batch));
    __asm__ volatile("mrs %0,cntvct_el0" : "=r"(end));
    report[used++] = end - start;
    if (status != 1)
      return;
  }
  unsigned bad = 0;
  for (unsigned r = 0; r < 16384; r++) {
    float total = 0;
    for (unsigned k = r * 40; k < (r + 1) * 40; k++) {
      int sum = 0;
      for (unsigned i = 0; i < 128; i++) {
        int w = ((bytes[k * 34 + 2 + i / 4] >> ((i % 4) * 2)) & 3) - 1;
        sum += w * (int8_t)bytes[22282240 + (k % 40) * 128 + i];
      }
      float factor =
          (float[]){0.333251953125f, -1.0f, 2.0f, 1.0009765625f}[k % 4] *
          ((float *)(out + 22287360))[(k % 40) / 2];
      total += (float)sum * factor;
    }
    if (total != ((volatile float *)result)[r])
      bad++;
  }
  report[used++] = bad;
  report[used++] = 0x4350554d41543031;
  for (unsigned block = 0; block < 40; block++) {
    cpu_bias[block] = 0;
    for (unsigned i = 0; i < 128; i++) {
      int8_t value = bytes[22282240 + block * 128 + i];
      cpu_bias[block] += value;
      cpu_input[block * 128 + (i % 4) * 32 + i / 4] = (uint8_t)value;
    }
  }
  for (unsigned repeat = 0; repeat < 10; repeat++) {
    __asm__ volatile("mrs %0,cntvct_el0" : "=r"(start));
    cpu_planar(bytes, (const int8_t *)cpu_input,
               (const float *)(out + 22287360), cpu_bias, cpu_output, 5120,
               16384);
    __asm__ volatile("mrs %0,cntvct_el0" : "=r"(end));
    report[used++] = end - start;
  }
  unsigned cpu_bad = 0;
  for (unsigned r = 0; r < 16384; r++) {
    if (((volatile float *)result)[r] != cpu_output[r])
      cpu_bad++;
  }
  report[used++] = cpu_bad;
  report[used++] = 0x4d454d4341505331;
  report[used++] = reg(p, 51);
  report[used++] = reg(p, 57);
  report[used++] = reg(p, 59);
  report[used++] = reg(p, 76);

  uint32_t destroy[] = {0};
  command(p, b, h, 1144, destroy, 1);
  dx = 0;
}
// ------------------------=
// FUNC: commands
// DESC: Exercises start, no-op and stop on the isolated guest command queue
// without installing an OS driver.
// ------------------=
static void commands(Pci *p, Boot *b) {
  Status(A * alloc)(uint32_t, uint32_t, size_t, uint64_t *) = (void *)b->f[2];
  uint64_t pa = 0;
  report[used++] = 0x434d4450524f4245;
  report[used++] = reg(p, 1);
  report[used++] = reg(p, 20);
  Status st = alloc(0, 4, 1, &pa);
  report[used++] = st;
  if (st)
    return;
  CB *h = (void *)pa;
  memset(h, 0, 4096);
  uint32_t *c = (void *)(pa + 64);
  setreg(p, 20, 1);
  c[0] = 0;
  submit(p, b, h, 63, 4);
  c[0] = 1;
  c[1] = 1;
  c[2] = 0;
  if (submit(p, b, h, 63, 12) == 1) {
    submit(p, b, h, 0, 0);
    compute(p, b, h);
    dx = 0;
    c[0] = 1;
    c[1] = 0;
    c[2] = 0;
    submit(p, b, h, 63, 12);
  }
}
// ------------------------=
// FUNC: efi_main
// DESC: Enumerates bounded PCI devices, records actual GPU capability values
// and writes binary evidence on disposable test media.
// ------------------=
Status A efi_main(void *image, System *s) {
  (void)image;
  Boot *b = s->boot;
  Status(A * locate)(uint32_t, Guid *, void *, size_t *, void ***) =
      (void *)b->f[36];
  Status(A * handle)(void *, Guid *, void **) = (void *)b->f[16];
  Status(A * free_pool)(void *) = (void *)b->f[6];
  Status(A * watchdog)(size_t, uint64_t, size_t, void *) = (void *)b->f[29];
  watchdog(0, 0, 0, 0);
  report[used++] = 0x494e464750553031;
  report[used++] = 1;
  report[used++] = 0;
  size_t count = 0;
  void **handles = 0;
  Status st = locate(2, &pci_guid, 0, &count, &handles);
  report[used++] = st;
  if (!st) {
    for (size_t i = 0; i < count && i < 128 && used + 350 < 512; i++) {
      Pci *p = 0;
      if (handle(handles[i], &pci_guid, (void **)&p))
        continue;
      uint32_t cfg[16] = {0};
      if (p->read(p, 2, 0, 16, cfg))
        continue;
      if ((cfg[2] >> 24) != 3)
        continue;
      report[used++] = cfg[0];
      report[used++] = cfg[2];
      for (size_t j = 4; j < 10; j++)
        report[used++] = cfg[j];
      if (cfg[0] == 0x040515ad || cfg[0] == 0x040615ad) {
        mmio = cfg[0] == 0x040615ad;
        uint32_t id = reg(p, 0), caps = reg(p, 17);
        report[used++] = id;
        report[used++] = caps;
        report[used++] = reg(p, 47);
        const uint32_t ids[] = {0, 4, 5, 95, 244, 258};
        for (size_t j = 0; j < 6; j++) {
          report[used++] = ids[j];
          report[used++] = (caps & 0x08000000) ? cap(p, ids[j]) : 0;
        }
        if (mmio && (caps & 0x19000000) == 0x19000000 && cap(p, 258) == 1)
          commands(p, b);
      }
    }
    free_pool(handles);
  }
  report[2] = used;
  handles = 0;
  count = 0;
  st = locate(2, &fs_guid, 0, &count, &handles);
  if (!st) {
    for (size_t i = 0; i < count && i < 16; i++) {
      Fs *fs = 0;
      File *root = 0, *file = 0;
      if (handle(handles[i], &fs_guid, (void **)&fs) || fs->open(fs, &root))
        continue;
      uint16_t name[] = {'g', 'p', 'u', '-', 'c', 'a', 'p',
                         's', '.', 'b', 'i', 'n', 0};
      size_t bytes = used * 8;
      if (!root->open(root, &file, name, 0x8000000000000003ull, 0)) {
        file->write(file, &bytes, report);
        file->close(file);
      }
      root->close(root);
    }
    free_pool(handles);
  }
  // Shut down only the disposable guest after the closed file has been flushed.
  void **runtime = (void **)((unsigned char *)s->runtime + 24);
  void(A * reset)(uint32_t, Status, size_t, void *) = (void *)runtime[10];
  reset(2, 0, 0, 0);
  return 0;
}
