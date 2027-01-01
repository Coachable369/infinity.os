"""Sample simultaneous process tree bytes on macOS or Linux. Never sum independent high water marks."""
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import sys
import time

if sys.platform=='darwin':
    lib=c.CDLL('/usr/lib/libproc.dylib')
    class Usage(c.Structure):
        _fields_=[('uuid',c.c_ubyte*16)]+[(n,c.c_uint64) for n in ('user','system','idle','wake','page','wired','rss','physical','start','exit')]

# ------------------------=
# FUNC: measure
# DESC: Read resident and physical charges plus direct children in one bounded traversal.
# ------------------=
def measure(pid):
    if sys.platform=='darwin':
        u=Usage()
        if lib.proc_pid_rusage(pid,0,c.byref(u)):
            return 0,0,[]
        children=(c.c_int*256)()
        n=lib.proc_listchildpids(pid,children,c.sizeof(children))
        if n>=256:
            raise ValueError('worker quota exceeded')
        return u.rss,u.physical,list(children[:max(n,0)])
    folder=Path('/proc')/str(pid)
    try:
        pages=(folder/'statm').read_text().split()
        children=set()
        for task in (folder/'task').iterdir():
            children.update(map(int,(task/'children').read_text().split()))
        return int(pages[1])*os.sysconf('SC_PAGE_SIZE'),0,children
    except (OSError,IndexError):
        return 0,0,[]

# ------------------------=
# FUNC: monitor
# DESC: Observe only a new child and its descendants, excluding this observer.
# ------------------=
def monitor(argv):
    path=Path(argv[1])
    summary=path.with_suffix('.memory.json')
    if summary.exists():
        raise FileExistsError(summary)
    cmd=[sys.executable,'-Bu',str(Path(__file__).with_name('run.py')),*argv]
    child=subprocess.Popen(cmd)
    start=last=time.monotonic()
    peak=physical=n=gap=workers=0
    try:
        while child.poll() is None:
            rss=charge=0
            seen=set()
            todo=[child.pid]
            while todo:
                pid=todo.pop()
                if pid in seen or pid<=0:
                    continue
                seen.add(pid)
                r,f,children=measure(pid)
                rss+=r
                charge+=f
                todo.extend(children)
            now=time.monotonic()
            gap=max(gap,now-last)
            last=now
            workers=max(workers,len(seen)-1)
            peak=max(peak,rss)
            physical=max(physical,charge)
            n+=1
            time.sleep(.005)
    finally:
        if child.poll() is None:
            child.terminate()
            child.wait()
    if child.returncode:
        raise SystemExit(child.returncode)
    summary.write_text(json.dumps(dict(rss=peak,physical=physical or None,samples=n,seconds=last-start,
                                       max_gap=gap,max_workers=workers,platform=sys.platform)))

if __name__=='__main__':
    monitor(sys.argv[1:])
