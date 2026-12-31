"""Bounded, domain-independent structural alignment with an explicit ambiguity boundary."""
from collections import Counter
from acf.graph import TOKEN

# ------------------------=
# FUNC: align
# DESC: Jointly refine directed neighborhood equivalence classes. Return only uniquely supported correspondences.
# ------------------=
def align(left,right,rounds=8):
    if type(rounds)!=int or not 1<=rounds<=16 or not 0<len(left)==len(right)<=96:
        raise ValueError('alignment quota')
    networks = []
    for edges in (left,right):
        if any(len(pair)!=2 or pair[0]==pair[1] or not all(TOKEN.fullmatch(k) for k in pair) for pair in edges):
            raise ValueError('bad relation')
        if len(set(map(tuple,edges)))!=len(edges):
            raise ValueError('duplicate edge')
        nodes = {item for pair in edges for item in pair}
        if len(nodes)>32:
            raise ValueError('too many roles')
        graph = {node:([],[]) for node in nodes}
        for a,b in edges:
            graph[a][0].append(b)
            graph[b][1].append(a)
        networks.append(graph)
    colors = [dict.fromkeys(net,0) for net in networks]
    if len(colors[0])!=len(colors[1]):
        return {}
    for _ in range(rounds):
        codes = {}
        updated = []
        for net,old in zip(networks,colors):
            new = {}
            for k,(out,inc) in net.items():
                signature = (old[k],tuple(sorted(old[v] for v in out)),tuple(sorted(old[v] for v in inc)))
                new[k] = codes.setdefault(signature,len(codes))
            updated.append(new)
        counts = Counter(updated[0].values())
        if counts!=Counter(updated[1].values()):
            return {}
        stable = len(counts)==len(set(colors[0].values()))
        colors = updated
        if stable or len(counts)==len(colors[0]):
            break
    inverse = {v:k for k,v in colors[1].items() if counts[v]==1}
    result = {k:inverse[v] for k,v in colors[0].items() if v in inverse}
    targets = set(map(tuple,right))
    if any((result[a],result[b]) not in targets for a,b in left if a in result and b in result):
        return {}
    return result
