#ifndef INFINITY_POINTER_EDGES_H
#define INFINITY_POINTER_EDGES_H
#include <stdint.h>
#define INFINITY_POINTER_EDGE_MAGIC 0x50455131u
#define INFINITY_POINTER_EDGE_CAPACITY 64u
typedef struct {uint32_t write,read,overflow;uint8_t latest,padding[3],buttons[64];} InfinityPointerEdges;
_Static_assert(sizeof(InfinityPointerEdges)==80,"Pointer edge handoff size");
// ------------------------=
// FUNC: infinity_pointer_edge
// DESC: Preserves button transitions across expensive frames without filling the bounded queue with unchanged motion reports.
// ------------------=
static inline void infinity_pointer_edge(InfinityPointerEdges *queue,uint8_t buttons) {
    buttons&=31;
    if(buttons==__atomic_load_n(&queue->latest,__ATOMIC_RELAXED))return;
    __atomic_store_n(&queue->latest,buttons,__ATOMIC_RELEASE);
    uint32_t write=__atomic_load_n(&queue->write,__ATOMIC_RELAXED),read=__atomic_load_n(&queue->read,__ATOMIC_ACQUIRE);
    if(write-read>=INFINITY_POINTER_EDGE_CAPACITY){__atomic_fetch_add(&queue->overflow,1,__ATOMIC_RELEASE);return;}
    queue->buttons[write%INFINITY_POINTER_EDGE_CAPACITY]=buttons;
    __atomic_store_n(&queue->write,write+1,__ATOMIC_RELEASE);
}
#endif
