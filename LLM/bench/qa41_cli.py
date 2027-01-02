"""Behavioral CLI check for experimental transfer reasoning and conversation isolation."""
import json
import subprocess
import sys

from qa40_workspace import ROOT,BASE,output,require,folder,read,digest,save,audit26


# ------------------------=
# FUNC: exercise
# DESC: Assert state, values and reversible choices across two independently opened readers.
# ------------------=
def exercise(out,prose=False):
    baseline=folder(92232)/'baseline.json'
    require(digest(baseline)==BASE)
    lock=read(baseline)
    require(audit26()==lock['before'])
    args=[sys.executable,'-Bu',str(ROOT/'reading_cli.py'),str(folder(84835)/'language.bin'),
          str(folder(84857)/'projections.json'),'--evidence',str(folder(85858)/'evidence.bin'),
          '--quantities',str(folder(86532)/'quantity.bin'),'--verify','--relations','--compose',
          '--roll-sha256',lock['binary'],'--reason','--workspace','--events','--chat']
    question='Who held the brass token immediately before Aro?'
    story='Zed handed a map to Aro. Aro took a jar. Zed went to the hall. What did Zed give to Aro?'
    lines=[question,'Niko holds a brass token.','The brass token was handed to Zed by Niko.',
           'Zed passed it to Aro.',question,'Who received the brass token?','/reset',question,
           story,story+' A) jar B) map Answer A or B.',story+' A) map B) jar Answer A or B.']
    if prose:
        args.append('--prose')
        order='Three racers: Nix, Sal and Jun. Nix finished above Sal. Jun finished last.'
        lines.extend([order+' Who finished second?',
                      order+' A) Sal finished second. B) Jun finished second. Answer A or B.',
                      order+' A) Jun finished second. B) Sal finished second. Answer A or B.',
                      order+' A) Nix finished first. B) Jun finished last. Answer A or B.',
                      'I see three red bells and a blue hat, and one yellow ball. How many bells are there?'])
    for i in range(2):
        proc=subprocess.run(args,input='\n'.join(lines)+'\n',capture_output=True,text=True,
                            timeout=90,check=True)
        rows=[json.loads(row) for row in proc.stdout.splitlines()]
        save(out,'process'+str(i),rows)
        require(len(rows)==len(lines))
        require(rows[0].get('value')!='zed' and rows[7].get('value')!='zed')
        require(all(row['route']=='context' for row in rows[1:4]))
        require(rows[3]['event']==dict(kind='give',sender='zed',recipient='aro',item='brass token'))
        require(rows[4].get('value')=='zed' and len(rows[4]['workspace']['events'])==2)
        require(rows[5]['route']=='clarify' and rows[5]['reason']=='ambiguous_handoff')
        require(rows[8].get('value')=='map' and [r['choice'] for r in rows[9:11]]==[1,0])
        if prose:
            require(rows[11].get('value')=='sal' and [r['choice'] for r in rows[12:15]]==[0,1,None])
            require(rows[15].get('value')=='3')
    require(audit26()==lock['before'])


if __name__=='__main__':
    require(sys.argv[1:] in ([],['--prose']))
    exercise(output(),bool(sys.argv[1:]))
