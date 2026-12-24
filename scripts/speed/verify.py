"""Check the measurements themselves: is every copied file identical, and does the disk agree with the measured time?
python verify.py [tool,tool]"""
from measure import *
from measure import _k
import hashlib,threading
def watch(d,stop,out):   # own process: when did the first and last change below a folder happen (same clock as the tests)
    h=win32file.CreateFile(d,1,7,None,3,win32con.FILE_FLAG_BACKUP_SEMANTICS,None); T=[None,None]
    def go():
        while True:
            try: win32file.ReadDirectoryChangesW(h,1<<20,True,0x1|0x2|0x8|0x10,None,None)
            except Exception: return
            n=time.perf_counter(); T[0]=T[0] or n; T[1]=n
    threading.Thread(target=go,daemon=True).start(); open(out,'w').write('ready')
    while not os.path.exists(stop): time.sleep(.05)
    time.sleep(.3); open(out,'w').write(' '.join(map(str,T)))
def digest(d): return {os.path.relpath(os.path.join(r,f),d):hashlib.blake2b(open(os.path.join(r,f),'rb').read(),digest_size=16).hexdigest() for r,_,F in os.walk(d) for f in F}
def check(op,tool,kind):
    n=f'{RUN}/check-{os.getpid()}-{next(_k)}'; b=n+'/b'; src=f'{R}/src/{kind}'; a=src; os.makedirs(b)
    if op!='copy': a=n+'/a'; sh(['robocopy',W(src),W(a),'/E','/MT:4'])
    stop,out=n+'/stop',WORK+'/watch.txt'
    if os.path.exists(out): os.remove(out)
    w=subprocess.Popen([sys.executable,HERE+'/verify.py','watch',a if op=='delete' else b,stop,out])
    while not os.path.exists(out): time.sleep(.02)
    try:
        quiet(); s,ok=transfer(op,tool,kind,a,b); time.sleep(.8); open(stop,'w').close(); w.wait(); f,l=map(float,open(out).read().split())
        same=digest(b)==digest(src) if op!='delete' else ok
        print(f'{op} {kind:5}{tool:11} measured {s:7.3f}  disk activity {l-f:7.3f}  identical: {same}',flush=True); return bool(same)
    finally: w.kill(); wipe(n)
if __name__=='__main__':
    if sys.argv[1:2]==['watch']: watch(*sys.argv[2:]); sys.exit()
    only=sys.argv[1].split(',') if len(sys.argv)>1 else None; bad=0
    with turn():
        for op,kind,tools in (('copy','tree','core corefast desktop robocopy8 fastcopy teracopy explorer tc dc far'),('copy','flat','core desktop'),('copy','big','core desktop robocopy8 dc tc fastcopy explorer'),
                              ('move','flat','core desktop fastcopy explorer tc dc far'),('delete','tree','core desktop rmdir fastcopy explorer tc far')):
            for t in tools.split():
                if only and t not in only: continue
                try: bad+=not check(op,t,kind)
                except Exception as e: bad+=1; print(op,kind,t,'ERROR',repr(e)[:200],flush=True)
            closeall()
    sys.exit(bad>0)
