"""Evidence precedence for the opt-in CPU research reader. No release or profile write privileges."""
import math
from .tasks import parse_task
from .native import Native
from .engine import Fabric
from experimental12 import Research

# ------------------------=
# FUNC: resolve
# DESC: Keep a direct decision unless an explicit derivation is required. Never mix incomparable score scales.
# ------------------=
def resolve(fabric,text,margin):
    if not math.isfinite(margin):
        raise ValueError('invalid evidence')
    try:
        goal,context = parse_task(text)
    except ValueError:
        return margin,None
    if context is None and margin:
        return margin,None
    answer = fabric.decide(goal,context=context)
    if answer.index is None:
        return 0.,answer
    return (1-2*answer.index)*max(1e-12,abs(answer.scores[0]-answer.scores[1])),answer

class Reader:
    # ------------------------=
    # FUNC: __init__
    # DESC: Start immutable CPU resources and maintain aggregate usage without retaining user prompts.
    # ------------------=
    def __init__(self):
        self.reader = Research()
        self.native = Native()
        try:
            self.fabric = Fabric(self.native)
        except BaseException:
            self.native.close()
            raise
        self.requests = self.explored = self.cycles = 0

    # ------------------------=
    # FUNC: batch
    # DESC: Serve the standard choice interface with no label, test name or question position supplied.
    # ------------------=
    def batch(self,prompts):
        margins = self.reader.batch(prompts)
        for i,text in enumerate(prompts):
            self.requests += 1
            margins[i],answer = resolve(self.fabric,text,margins[i])
            if answer is not None:
                self.explored += 1
                self.cycles += answer.stats['cycles']
        return margins

    # ------------------------=
    # FUNC: close
    # DESC: Close the private native worker.
    # ------------------=
    def close(self):
        self.native.close()
