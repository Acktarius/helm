"""One heavy command at a time on this computer, so builds never disturb a measurement.
python turn.py <command...>   waits for its turn, runs the command, gives the turn back (also when it is killed)."""
import contextlib,msvcrt,os,shutil,subprocess,sys,time
@contextlib.contextmanager
def turn(what=''):
    if os.environ.get('HELM_SPEED_TURN'): yield; return   # already inside a turn
    d=os.environ['LOCALAPPDATA']+'/helm-speed'; os.makedirs(d,exist_ok=True); told=False
    with open(d+'/turn.lock','a+') as f:
        while True:
            f.seek(0)
            try: msvcrt.locking(f.fileno(),msvcrt.LK_NBLCK,1); break
            except OSError:
                if not told: print('waiting for another build or measurement',file=sys.stderr,flush=True); told=True
                time.sleep(1)
        os.environ['HELM_SPEED_TURN']=str(os.getpid())
        try: yield
        finally:
            del os.environ['HELM_SPEED_TURN']; f.seek(0); msvcrt.locking(f.fileno(),msvcrt.LK_UNLCK,1)
if __name__=='__main__':
    with turn(): sys.exit(subprocess.run([shutil.which(sys.argv[1]+'.cmd') or shutil.which(sys.argv[1]) or sys.argv[1],*sys.argv[2:]]).returncode)
