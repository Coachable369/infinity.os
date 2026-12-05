/* Dry allocation planning only: never computes an uninitialized tensor or generates pixels. */
#define IMAGE_NATIVE 1
#include "block-types.hpp"
#include "model-stream.hpp"
#include "vae.hpp"
#include "ggml-backend-impl.h"
#include <cassert>
#include <cstdio>

// ------------------------=
// FUNC: image_fail
// DESC: Converts real graph assertion failures into a failing bounded allocation probe.
// ------------------=
extern "C" void image_fail(int error) { throw static_cast<uint32_t>(error); }
// ------------------------=
// FUNC: image_assert
// DESC: Preserves native graph validation while withholding inference execution.
// ------------------=
extern "C" void image_assert(const char *, unsigned) { image_fail(IMAGE_ENGINE); }

// ------------------------=
// FUNC: log_printf
// DESC: Suppresses unrelated upstream prose while preserving the dry graph's typed measurements.
// ------------------=
void log_printf(enum sd_log_level_t, const char *, int, const char *, ...) {}

struct RequestedAllocation {size_t bytes=0;unsigned calls=0;};

// ------------------------=
// FUNC: record_allocation
// DESC: Records GGML's final planned buffer requirement and deliberately refuses physical activation allocation.
// ------------------=
static ggml_backend_buffer_t record_allocation(ggml_backend_buffer_type_t type, size_t bytes) {
    auto &request=*static_cast<RequestedAllocation *>(type->context);
    request.bytes=bytes;++request.calls;
    return nullptr;
}

struct VaeShapeProbe : AutoEncoderKL {
    unsigned f16_parameters=0,f32_parameters=0;
    // ------------------------=
    // FUNC: VaeShapeProbe
    // DESC: Uses exactly the production full F32 decode-only VAE architecture with bounded parameter storage.
    // ------------------=
    explicit VaeShapeProbe(ggml_backend_t backend) : AutoEncoderKL(backend,GGML_TYPE_F32,true) {
        size_t parameter_bytes=0;
        for(auto tensor=ggml_get_first_tensor(params_ctx);tensor;tensor=ggml_get_next_tensor(params_ctx,tensor)) {
            assert(tensor->type==GGML_TYPE_F32 || tensor->type==GGML_TYPE_F16);
            if(tensor->type==GGML_TYPE_F16) {assert(tensor->ne[2]>1 || tensor->ne[3]>1);++f16_parameters;}
            else ++f32_parameters;
            parameter_bytes+=ggml_nbytes(tensor);
        }
        assert(parameter_bytes>0 && parameter_bytes<512*1024*1024 && f16_parameters && f32_parameters);
        assert(alloc_params_buffer());
    }

    // ------------------------=
    // FUNC: measure
    // DESC: Builds the real VAE graph, runs its real liveness allocator and CPU scratch planner, and emits separate bounded requirements.
    // ------------------=
    void measure(unsigned latent) {
        ggml_init_params input_params={1024*1024,nullptr,false};
        auto input_context=ggml_init(input_params);
        assert(input_context);
        auto input=ggml_new_tensor_4d(input_context,GGML_TYPE_F32,latent,latent,4,1);
        reset_compute_ctx();
        auto graph=build_graph(input,true);
        assert(graph && graph->n_nodes>0);
        auto output=graph->nodes[graph->n_nodes-1];
        assert(output->type==GGML_TYPE_F32 && output->ne[0]==latent*8 && output->ne[1]==latent*8
               && output->ne[2]==3 && output->ne[3]==1);
        auto buffer_type=*ggml_backend_cpu_buffer_type();
        RequestedAllocation requested;
        buffer_type.context=&requested;
        buffer_type.iface.alloc_buffer=record_allocation;
        auto allocator=ggml_gallocr_new(&buffer_type);
        assert(allocator);
        assert(!ggml_gallocr_reserve(allocator,graph));
        assert(requested.calls==1 && requested.bytes>0);
        const auto plan=ggml_graph_plan(graph,1);
        const size_t params=ggml_backend_buffer_get_size(params_buffer);
        const size_t metadata=ggml_get_mem_size(params_ctx)+ggml_get_mem_size(compute_ctx);
        const size_t input_storage=ggml_get_mem_size(input_context);
        std::printf("{\"latent\":%u,\"output\":%u,\"nodes\":%d,\"parameter_bytes\":%zu,"
                    "\"activation_bytes\":%zu,\"cpu_scratch_bytes\":%zu,\"context_bytes\":%zu,"
                    "\"input_context_bytes\":%zu,\"output_bytes\":%zu,\"component_sum_bytes\":%zu,"
                    "\"f16_parameter_tensors\":%u,\"f32_parameter_tensors\":%u,\"inference_executed\":false}\n",latent,latent*8,graph->n_nodes,params,
                    requested.bytes,plan.work_size,metadata,input_storage,ggml_nbytes(output),
                    params+requested.bytes+plan.work_size+metadata+input_storage,f16_parameters,f32_parameters);
        ggml_gallocr_free(allocator);
        free_compute_ctx();
        ggml_free(input_context);
    }
};

// ------------------------=
// FUNC: main
// DESC: Measures current, larger and full-frame VAE graph sizes without loading checkpoint data or changing production tiling.
// ------------------=
int main() {
    std::setvbuf(stdout,nullptr,_IONBF,0);
    auto backend=ggml_backend_cpu_init();
    {
        VaeShapeProbe probe(backend);
        for(unsigned latent:{32u,64u,128u})probe.measure(latent);
    }
    ggml_backend_free(backend);
    return 0;
}
