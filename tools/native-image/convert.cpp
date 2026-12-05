#include "stable-diffusion.h"
#include <cstdio>

// ------------------------=
// FUNC: main
// DESC: Converts one pinned full checkpoint with the private UNet-only matrix quantization policy.
// ------------------=
int main(int argc, char **argv) {
    if (argc != 4) { std::fprintf(stderr, "usage: sd-image-convert INPUT OUTPUT VAE\n"); return 2; }
    return convert(argv[1], argv[3], argv[2], SD_TYPE_Q4_0) ? 0 : 1;
}
