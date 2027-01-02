"""Local release dispatch for typed problems and bounded choice tasks, with native chat passthrough."""
import argparse
import json
import sys
import time

from reader_release import REGISTRY,ROOT,resolve,load,digest
from versions import read


# ------------------------=
# FUNC: request
# DESC: Route only explicit structured inputs or a complete choice question, leaving native modes untouched.
# ------------------=
def request(args):
    rest = list(args)
    while rest and rest[0] in ('--inspect','--stats'):
        rest.pop(0)
    if rest and rest[0] in ('--problem','--choice'):
        return True
    return bool(rest and not rest[0].startswith('--') and ' A) ' in ' '.join(rest)
                and ' B) ' in ' '.join(rest) and rest[-1].endswith('Answer A or B.'))


# ------------------------=
# FUNC: check_workers
# DESC: Enforce the same pinned native pair for all experimental routes.
# ------------------=
def check_workers():
    # The two CPU workers were evaluated as a pair. Rebuilding with different
    # features invalidates the reader's replay even when the source is identical.
    lock = ROOT/'bench/results/acf/recheck.json'
    if digest(lock)!='580c5f084fae1ad48f9cbc370018488fcccf066190773e0ae80163752395b80b':
        raise ValueError('reader worker lock mismatch')
    for name,pin in read(lock)['files_sha'].items():
        if name.startswith('build/cargo/release/') and digest(ROOT.parent/name)!=pin:
            raise ValueError('reader worker mismatch: '+name)

# ------------------------=
# FUNC: run
# DESC: Verify the active reader and resolve decisions with no access to a user's own memory.
# ------------------=
def run(args,version=None,structured=False):
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--problem',action='store_true')
    mode.add_argument('--choice',action='store_true')
    parser.add_argument('--inspect',action='store_true')
    parser.add_argument('--stats',action='store_true')
    parser.add_argument('input',nargs='+')
    options = parser.parse_args(args)
    start = time.perf_counter()
    folder,release = resolve(version)
    check_workers()
    use_pose = release['version']=='0.13.0' and not options.problem
    if use_pose:
        from pose_release import open_verified
        engine = open_verified(release)
    else:
        engine = load(folder/'training.json',release['profile'])
    try:
        from adaptive_cli import analyze,inspect
        try:
            payload = ' '.join(options.input)
            if use_pose:
                value = engine.batch([payload])[0]
                trace = engine.traces[0]
                answer = dict(choice=int(value<0) if value else None,
                              reconsidered=bool(trace['amhr'].get('reconsidered')
                                                or trace.get('pose',{}).get('views',0)>1),
                              reader=release['version'],margin=value)
                if 'pose' in trace:
                    answer['pose'] = trace['pose']
            else:
                answer = analyze(engine,payload,options.problem)
        except (KeyError,ValueError,TypeError,RecursionError) as error:
            parser.error(str(error))
        if options.inspect:
            print(engine.inspection(trace) if use_pose else
                  inspect(engine.last) or 'ACF retained the original decision.',file=sys.stderr)
        if options.stats:
            print(f"Guarded {release['version']} · Core {release['base']} · {(time.perf_counter()-start)*1000:.2f} ms",file=sys.stderr)
        if structured or options.problem or options.choice:
            print(json.dumps(answer))
        elif answer['choice'] is not None:
            print(('A','B')[answer['choice']])
        else:
            raise SystemExit('Ariaes could not resolve this choice confidently.')
    finally:
        engine.close()


# ------------------------=
# FUNC: main
# DESC: Preserve pinned core versions, interactive generation, raw protocols and old registry semantics.
# ------------------=
def main(args):
    if args[:1]==['--amhr']:
        check_workers()
        from ali_reader import cli
        from amhr_prose import Reconsider
        return cli(args[1:],Reconsider)
    if args[:1]==['--amhr-v1']:
        check_workers()
        from ali_reader import cli
        from amhr_reader import Reflection
        return cli(args[1:],Reflection)
    if args[:1]==['--aca'] or args[:2] in (['--promoted','--aca'],['--adaptive','--aca']):
        check_workers()
        from ali_reader import cli
        from aca_reader import Arbitration
        return cli(args[1:] if args[0]=='--aca' else args[2:],Arbitration)
    if args[:1]==['--ali'] or args[:2] in (['--promoted','--ali'],['--adaptive','--ali']):
        check_workers()
        from ali_reader import cli
        return cli(args[1:] if args[0]=='--ali' else args[2:])
    if args==['versions']:
        print(json.dumps(dict(read(),readers=read(REGISTRY)),indent=2))
        return
    if args[0]=='--adaptive':
        return run(args[1:],structured=True)
    if args[0]=='--version' and len(args)>1 and args[1] in read(REGISTRY)['versions']:
        if request(args[2:]):
            return run(args[2:],version=args[1])
        folder,entry = resolve(args[1])
        args = ['--version',entry['base'],*args[2:]]
    elif args[0]=='--promoted' and request(args[1:]):
        return run(args[1:])
    import runpy
    sys.argv = [str(ROOT/'versions.py'),*args]
    runpy.run_path(sys.argv[0],run_name='__main__')

if __name__=='__main__':
    main(sys.argv[1:])
