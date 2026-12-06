/* Included inside the pinned GGML C unit after all forward kernels and planning. */
struct image_graph_phase {struct ggml_compute_params params;struct ggml_tensor *node;};
// ------------------------=
// FUNC: image_graph_task
// DESC: Gives one disjoint native task its upstream GGML task index and unchanged tensor operation.
// ------------------=
static void image_graph_task(void *context,unsigned index) {
    struct image_graph_phase *phase=context;struct ggml_compute_params params=phase->params;
    params.ith=(int)index;ggml_compute_forward(&params,phase->node);
}
// ------------------------=
// FUNC: image_graph_compute
// DESC: Runs unchanged GGML phases with native fork/join ownership instead of POSIX threads or cross-worker graph barriers.
// ------------------=
static enum ggml_status image_graph_compute(struct ggml_cgraph *graph,struct ggml_cplan *plan) {
    GGML_ASSERT(plan && plan->n_threads>0 && plan->n_threads<=8);
    GGML_ASSERT(!plan->work_size || plan->work_data);
    for(int i=0;i<graph->n_nodes;i++) {
        image_check();struct ggml_tensor *node=graph->nodes[i];
        int tasks=ggml_get_n_tasks(node,plan->n_threads);
        struct image_graph_phase phase={{GGML_TASK_TYPE_INIT,0,tasks,plan->work_size,plan->work_data},node};
        if(GGML_OP_HAS_INIT[node->op])image_parallel_run(image_graph_task,&phase,(unsigned)tasks);
        phase.params.type=GGML_TASK_TYPE_COMPUTE;image_parallel_run(image_graph_task,&phase,(unsigned)tasks);
        phase.params.type=GGML_TASK_TYPE_FINALIZE;
        if(GGML_OP_HAS_FINALIZE[node->op])image_parallel_run(image_graph_task,&phase,(unsigned)tasks);
        image_check();
    }
    return GGML_STATUS_SUCCESS;
}
