#define IMAGE_NATIVE 1
#include "block-types.hpp"
#include "model-stream.hpp"
#include "ggml_extend.hpp"
#include <cassert>
#include <cstdint>

// ------------------------=
// FUNC: image_fail
// DESC: Observes the native job's typed fatal boundary without terminating the host test process.
// ------------------=
extern "C" void image_fail(int error) { throw static_cast<uint32_t>(error); }

// ------------------------=
// FUNC: image_assert
// DESC: Keeps production graph assertions observable as typed failures in the host-only cast fixture.
// ------------------=
extern "C" void image_assert(const char *, unsigned) { image_fail(IMAGE_ENGINE); }

// ------------------------=
// FUNC: main
// DESC: Exercises real graph-node concrete and ancestor casts, parameter initialization, and wrong/null membership rejection without RTTI.
// ------------------=
int main() {
    auto linear = std::make_shared<Linear>(8, 4);
    std::shared_ptr<GGMLBlock> base = linear;
    assert(image_block_cast<Linear>(base).get() == linear.get());
    assert(image_block_cast<UnaryBlock>(base).get() == linear.get());
    assert(image_block_cast<GGMLBlock>(base).get() == linear.get());
    auto norm = std::make_shared<GroupNorm32>(32);
    base = norm;
    assert(image_block_cast<GroupNorm>(base).get() == norm.get());
    assert(image_block_cast<GroupNorm32>(base).get() == norm.get());
    for (auto candidate : {std::shared_ptr<GGMLBlock>(norm), std::shared_ptr<GGMLBlock>()}) {
        bool rejected = false;
        try { (void)image_block_cast<Linear>(candidate); }
        catch (uint32_t error) { rejected = error == IMAGE_MODEL; }
        assert(rejected);
    }
    ggml_init_params params = {1024 * 1024, nullptr, false};
    auto context = ggml_init(params);
    assert(context);
    linear->init(context, GGML_TYPE_F32);
    auto input = ggml_new_tensor_2d(context, GGML_TYPE_F32, 8, 3);
    base = linear;
    auto result = image_block_cast<Linear>(base)->forward(context, input);
    assert(result && result->ne[0] == 4 && result->ne[1] == 3);
    ggml_free(context);
    return 0;
}
