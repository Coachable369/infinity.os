#ifndef INFINITY_IMAGE_BLOCK_TYPES_HPP
#define INFINITY_IMAGE_BLOCK_TYPES_HPP
#include "engine.h"
#include <memory>

// ------------------------=
// FUNC: image_type_tag
// DESC: Gives each reviewed graph block an immutable unique type identity without depending on runtime RTTI.
// ------------------=
template <class T> const void *image_type_tag() {
    static const unsigned char identity = 0;
    return &identity;
}

// ------------------------=
// FUNC: image_block_cast
// DESC: Checks concrete or ancestor membership before a graph-node downcast; mismatches terminate only the image job.
// ------------------=
template <class Target, class Source>
std::shared_ptr<Target> image_block_cast(const std::shared_ptr<Source> &source) {
#ifdef IMAGE_NATIVE
    if (!source || !source->image_is(image_type_tag<Target>())) image_fail(IMAGE_MODEL);
    return std::static_pointer_cast<Target>(source);
#else
    return std::dynamic_pointer_cast<Target>(source);
#endif
}
#endif
