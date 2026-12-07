#include <pthread.h>
#include <stdatomic.h>
#include <setjmp.h>
#include <stdint.h>
#include <stdlib.h>
#include <assert.h>
#include <stdio.h>
#include "engine.h"
static _Thread_local jmp_buf outer;
static _Thread_local uint64_t identity;
static atomic_uint id_source;
// ------------------------=
// FUNC: image_test_identity
// DESC: Supplies a stable identity for each host proof thread, replacing only the native CPU register adapter.
// ------------------=
uint64_t image_test_identity(void) {if(!identity)identity=atomic_fetch_add(&id_source,1)+1;return identity;}
// ------------------------=
// FUNC: image_fail
// DESC: Exercises the real per-lane escape before returning failure to the owning test thread.
// ------------------=
void image_fail(int code) {image_parallel_escape(code);longjmp(outer,code+1);}
struct task {image_team_task fn;void *context;size_t lane,count;};
// ------------------------=
// FUNC: helper
// DESC: Runs one production callback on an independent stack.
// ------------------=
static void *helper(void *arg) {struct task *t=arg;t->fn(t->context,t->lane,t->count);return NULL;}
static size_t capacity;
// ------------------------=
// FUNC: dispatch
// DESC: Finalizes bounded membership before publishing any helper, then joins every worker.
// ------------------=
static size_t dispatch(image_team_task fn,void *context,size_t request) {
 size_t count=capacity<request?capacity:request;struct task tasks[8];pthread_t threads[8];
 for(size_t i=1;i<count;i++){tasks[i]=(struct task){fn,context,i,count};assert(!pthread_create(&threads[i],NULL,helper,&tasks[i]));}
 fn(context,0,count);for(size_t i=1;i<count;i++)assert(!pthread_join(threads[i],NULL));return count;
}
struct state {atomic_uint arrived,visits[8];size_t expected;int fail;};
// ------------------------=
// FUNC: lane
// DESC: Verifies actual team membership and shared barrier escape on a failed participant.
// ------------------=
static void lane(void *arg,size_t index,size_t count) {
 struct state *s=arg;assert(count==s->expected);assert(index<count);assert(!atomic_fetch_add(&s->visits[index],1));
 atomic_fetch_add_explicit(&s->arrived,1,memory_order_release);
 while(atomic_load_explicit(&s->arrived,memory_order_acquire)<count)image_parallel_check();
 if(s->fail && index==count-1)image_fail(IMAGE_DEADLINE);
 if(s->fail)for(;;)image_parallel_check();
}
// ------------------------=
// FUNC: main
// DESC: Verifies partial capacity, serial fallback, cancellation propagation and immediate reuse of the real image team adapter.
// ------------------=
int main(void) {
 image_team_configure(dispatch);
 for(capacity=1;capacity<=6;capacity++)for(int fail=0;fail<=1;fail++) {
  static struct state s; s=(struct state){.expected=capacity,.fail=fail};int error=setjmp(outer);
  if(!error)image_team_run(lane,&s,8);
  assert(error==(fail?IMAGE_DEADLINE+1:0));
  for(size_t i=0;i<8;i++)assert(atomic_load(&s.visits[i])==(i<capacity));
 }
 image_team_configure(NULL);struct state s={.expected=1};image_team_run(lane,&s,8);assert(atomic_load(&s.arrived)==1);
 puts("image team adapter passed");return 0;
}
