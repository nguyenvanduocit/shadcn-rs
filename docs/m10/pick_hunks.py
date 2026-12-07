import sys,subprocess
path=sys.argv[1]; keep=set(int(x) for x in sys.argv[2].split(','))
d=subprocess.run(['git','diff','--',path],capture_output=True,text=True).stdout.splitlines(keepends=True)
head=[];hunks=[];cur=None
for l in d:
    if l.startswith('@@'):
        cur=[l];hunks.append(cur)
    elif cur is None: head.append(l)
    else: cur.append(l)
sys.stdout.write(''.join(head)+''.join(''.join(h) for i,h in enumerate(hunks,1) if i in keep))
