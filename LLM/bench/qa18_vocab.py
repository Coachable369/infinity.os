"""Record the support of local training language independently of the evaluation."""
from qa18_fit import phrases,output
from qa14_base import save,digest

out=output()
words={w.lower() for row,_ in phrases() for w in row}
save(out,'vocabulary',sorted(words))
print(digest(out/'vocabulary.json'))
