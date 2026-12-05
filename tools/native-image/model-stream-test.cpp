#define IMAGE_NATIVE 1
#include "model-stream.hpp"
#include <cassert>
#include <cstdint>
#include <vector>

static std::vector<unsigned char> resource(600000);
static unsigned checks;
static unsigned stop_at;

// ------------------------=
// FUNC: image_model_data
// DESC: Supplies one explicit immutable fixture resource to the production bounded stream implementation.
// ------------------=
extern "C" const unsigned char *image_model_data(const char *path, size_t *length) {
    if (std::strcmp(path, "/model.gguf")) return nullptr;
    *length = resource.size(); return resource.data();
}

// ------------------------=
// FUNC: image_check
// DESC: Observes the production stream's cancellation boundaries and terminates the test invocation when requested.
// ------------------=
extern "C" void image_check(void) {
    ++checks;
    if (stop_at && checks == stop_at) throw uint32_t(1);
}

// ------------------------=
// FUNC: main
// DESC: Verifies real bounded reads, offset failure, resource denial and mid-copy cancellation without using engine prose.
// ------------------=
int main() {
    for (size_t i = 0; i < resource.size(); ++i) resource[i] = static_cast<unsigned char>(i * 17);
    ImageInputStream denied("/outside.gguf", std::ios::binary);
    assert(!denied.is_open() && !denied);
    ImageInputStream writable("/model.gguf", std::ios::out);
    assert(!writable.is_open());
    ImageInputStream file("/model.gguf", std::ios::binary);
    assert(file.is_open() && file && file.tellg() == 0);
    unsigned char small[32] = {};
    file.seekg(91).read(reinterpret_cast<char *>(small), sizeof(small));
    assert(file && file.tellg() == 123);
    assert(std::memcmp(small, resource.data() + 91, sizeof(small)) == 0);
    file.seekg(-8, file.end).read(reinterpret_cast<char *>(small), 16);
    assert(!file && file.eof());
    assert(std::memcmp(small, resource.data() + resource.size() - 8, 8) == 0);
    file.seekg(-1, file.beg); assert(!file && file.tellg() == -1);
    file.seekg(INT64_MAX, file.end); assert(!file);
    file.seekg(0, file.beg); assert(file && file.tellg() == 0);
    std::vector<unsigned char> out(resource.size(), 0xA5);
    checks = 0; stop_at = 2;
    bool cancelled = false;
    try { file.read(reinterpret_cast<char *>(out.data()), out.size()); }
    catch (uint32_t) { cancelled = true; }
    assert(cancelled && checks == 2 && file.tellg() == 262144);
    assert(std::memcmp(out.data(), resource.data(), 262144) == 0);
    for (size_t i = 262144; i < out.size(); ++i) assert(out[i] == 0xA5);
    stop_at = 0; checks = 0;
    file.seekg(0).read(reinterpret_cast<char *>(out.data()), out.size());
    assert(file && out == resource && checks == 3);
    return 0;
}
