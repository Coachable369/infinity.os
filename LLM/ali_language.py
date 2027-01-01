"""Experimental grounding at the existing NSG to ARD boundary."""
from ali_binding import ROOT,read_model
from ali_vocab import Vocabulary,nouns
from nsg import Grounding,PRON,FUNCTION,tokens,re
from ard import relation
from ard_reason import infer
from dataclasses import replace

RUN=ROOT/'runs/20270101T101120162424Z-55884'
PINS={723:'943f4646206baaa1dbb9a204751d00539378ff3b3c4c304b120679aa568a0b77',
      791:'c4897cc4641649d2f3010adfb7c2347b14d7ea96a0c446a1c6ce5cf2d8d137bf',
      913:'179d6d7d083802d029b039508504c1bab2035ac4fea1877b1b69aa7d662b8bf8'}

class Language(Grounding):
    ordered=('faster',)

    # ------------------------=
    # FUNC: __init__
    # DESC: Reuse the original NSG entity encoder and immutable DAM journal view.
    # ------------------=
    def __init__(self,pair,store=None,*,domain='language',seed=723,binding=True,vocabulary=True,control=None):
        super().__init__(pair,store,control)
        self.binding=read_model(RUN/f'all-{seed}.json',PINS[seed]) if binding and not control else None
        self.lex=Vocabulary(store if vocabulary else None,domain)
        self.vocabulary=vocabulary
        self.evidence=[]

    # ------------------------=
    # FUNC: classify
    # DESC: Prefer verified domain bindings, refuse contested senses, otherwise use supervised directed evidence.
    # ------------------=
    def classify(self,span):
        memory=self.lex.resolve(span)
        if memory is not None:
            self.evidence.append(memory)
            if memory.verified and memory.concept in self.allowed:
                return [(memory.concept,.9)]
            return []
        if self.binding:
            return self.binding.rank(span)
        return super().classify(span)

    @property
    # ------------------------=
    # FUNC: allowed
    # DESC: Restrict learned phrases to the finite set of typed predicates.
    # ------------------=
    def allowed(self):
        from nsg_model import CLASSES
        return set(CLASSES)|{'faster','-faster'}

    # ------------------------=
    # FUNC: parse
    # DESC: Isolate trace data by request.
    # ------------------=
    def parse(self,text,state=None):
        self.evidence=[]
        return super().parse(text,state)

    # ------------------------=
    # FUNC: verdict
    # DESC: Validate the learned order dimension independently of other orderings.
    # ------------------=
    def verdict(self,text):
        return infer(self.parse(text).scene,extra_ordered=self.ordered)
