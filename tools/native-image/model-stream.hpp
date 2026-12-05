#ifndef INFINITY_IMAGE_MODEL_STREAM_HPP
#define INFINITY_IMAGE_MODEL_STREAM_HPP
#include "engine.h"
#ifdef IMAGE_NATIVE
#include <cstring>
#include <ios>
#include <string>
extern "C" const unsigned char *image_model_data(const char *, size_t *);

class ImageInputStream {
    const unsigned char *bytes_ = nullptr;
    size_t length_ = 0, cursor_ = 0;
    bool good_ = false;
public:
    static constexpr auto beg = std::ios::beg;
    static constexpr auto cur = std::ios::cur;
    static constexpr auto end = std::ios::end;
    // ------------------------=
    // FUNC: ImageInputStream
    // DESC: Opens only the immutable boot checkpoint without libc++ filesystem support or copying its contents.
    // ------------------=
    explicit ImageInputStream(const std::string &path, std::ios::openmode mode = std::ios::in) {
        if (mode & (std::ios::out | std::ios::app | std::ios::trunc)) return;
        bytes_ = image_model_data(path.c_str(), &length_); good_ = bytes_ != nullptr;
    }
    // ------------------------=
    // FUNC: is_open
    // DESC: Reports whether the exact immutable resource was granted.
    // ------------------=
    bool is_open() const { return bytes_ != nullptr; }
    // ------------------------=
    // FUNC: operator bool
    // DESC: Preserves the upstream reader's short-read and invalid-seek failure checks.
    // ------------------=
    explicit operator bool() const { return good_; }
    // ------------------------=
    // FUNC: eof
    // DESC: Reports the bounded resource end after a short read.
    // ------------------=
    bool eof() const { return cursor_ == length_; }
    // ------------------------=
    // FUNC: read
    // DESC: Copies only available bytes and checks cancellation between model chunks.
    // ------------------=
    ImageInputStream &read(char *destination, std::streamsize count) {
        if (!good_ || !destination || count < 0) { good_ = false; return *this; }
        size_t requested = static_cast<size_t>(count);
        size_t available = length_ - cursor_;
        if (requested > available) { requested = available; good_ = false; }
        while (requested) {
            image_check(); size_t chunk = requested > 262144 ? 262144 : requested;
            std::memcpy(destination, bytes_ + cursor_, chunk);
            cursor_ += chunk; destination += chunk; requested -= chunk;
        }
        return *this;
    }
    // ------------------------=
    // FUNC: seekg
    // DESC: Validates signed offsets against the immutable model rather than invoking host seek APIs.
    // ------------------=
    ImageInputStream &seekg(std::streamoff offset, std::ios::seekdir origin = std::ios::beg) {
        int64_t base = origin == beg ? 0 : origin == cur ? static_cast<int64_t>(cursor_)
            : origin == end ? static_cast<int64_t>(length_) : -1;
        if (!bytes_ || base < 0 || offset < -base || offset > static_cast<int64_t>(length_) - base) good_ = false;
        else { cursor_ = static_cast<size_t>(base + offset); good_ = true; }
        return *this;
    }
    // ------------------------=
    // FUNC: tellg
    // DESC: Returns the current private byte cursor or the standard failed-position sentinel.
    // ------------------=
    std::streamoff tellg() const { return good_ ? static_cast<std::streamoff>(cursor_) : -1; }
};
#else
#include <fstream>
using ImageInputStream = std::ifstream;
#endif
#endif
