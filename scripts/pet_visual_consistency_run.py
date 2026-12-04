#!/usr/bin/env python3
"""Record reproducible local v0.16.1 acceptance commands, never query a live instance."""
from pathlib import Path
import fcntl, json, os, subprocess, sys, time
repo=Path(__file__).resolve().parent.parent
out=repo/'artifacts/pet-visual-consistency'
out.mkdir(parents=True,exist_ok=True)
label=sys.argv[1]
args=sys.argv[2:]
cwd=repo/'studio-app' if label.startswith('native-build') else repo
env=dict(os.environ)
if label.startswith('native-'):
    env['CARGO_TARGET_DIR']=str(repo/'target/pet-visual-consistency-native')
    env['CARGO_NET_OFFLINE']='true'
if args and args[0]=='cargo' and 'test' in args:
    env['CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER']='python3 '+str(repo/'scripts/run_isolated_studio_test.py')
    env['TROFEO_TEST_OUTPUT']=str(out/'pixels')
start=time.time()
with (out/(label+'.log')).open('w') as log:
    p=subprocess.run(args,cwd=cwd,env=env,stdout=log,stderr=subprocess.STDOUT)
receipt=out/'commands.json'
lock=(out/'commands.lock').open('w')
fcntl.flock(lock,fcntl.LOCK_EX)
records=json.loads(receipt.read_text()) if receipt.exists() else []
records.append({'label':label,'command':args,'cwd':str(cwd.relative_to(repo)) or '.', 'env':{k:env[k] for k in ['CARGO_TARGET_DIR','CARGO_NET_OFFLINE','CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER','TROFEO_TEST_OUTPUT'] if k in env},'exit_code':p.returncode,'seconds':round(time.time()-start,2),'log':str((out/(label+'.log')).relative_to(repo))})
receipt.write_text(json.dumps(records,ensure_ascii=False,indent=2)+'\n')
print(label+': exit '+str(p.returncode))
sys.exit(p.returncode)
