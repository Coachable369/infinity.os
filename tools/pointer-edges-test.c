#include <string.h>
#include "../boot/common/pointer_edges.h"
static InfinityPointerEdges queue;
// ------------------------=
// FUNC: edge_fixture
// DESC: Creates the exact firmware handoff fixture, including counter rollover.
// ------------------=
void *edge_fixture(uint32_t start){memset(&queue,0,sizeof(queue));queue.write=start;queue.read=start;return &queue;}
// ------------------------=
// FUNC: edge_push
// DESC: Invokes the real firmware transition producer.
// ------------------=
void edge_push(uint8_t buttons){infinity_pointer_edge(&queue,buttons);}
