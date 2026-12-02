"""End-to-end checks against an isolated, USB-disabled Studio process.

Usage: python3 scripts/test_studio_api.py [path/to/trofeo-studio]
No third-party Python packages or attached LCD required.
"""
import copy
import io
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile

binary = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/release/trofeo-studio').resolve()
checks = []


def check(name, condition):
    assert condition, name
    checks.append(name)
    print('PASS', name, flush=True)


with tempfile.TemporaryDirectory(prefix='trofeo-studio-test-') as tmp:
    root = Path(tmp)
    log = (root / 'server.log').open('w')
    proc = None
    def start():
        global proc, base, token
        env = dict(os.environ, TROFEO_AGENT_HOME=str(root/'empty-agent-home'))
        for provider in ['KIMI','CODEX','CLAUDE','CURSOR','DSH']: env.pop('TROFEO_'+provider+'_SESSIONS',None)
        proc = subprocess.Popen([str(binary), 'serve', '--data-dir', str(root), '--demo', '--no-usb'], stdout=log, stderr=log,env=env)
        for _ in range(150):
            if (root / 'instance.json').exists():
                info = json.loads((root / 'instance.json').read_text())
                parsed = urllib.parse.urlsplit(info['url'])
                base = f'{parsed.scheme}://{parsed.netloc}'
                token = urllib.parse.parse_qs(parsed.fragment)['token'][0]
                return
            if proc.poll() is not None:
                raise RuntimeError((root / 'server.log').read_text())
            time.sleep(.1)
        raise RuntimeError('Server startup timeout')

    def stop():
        if proc and proc.poll() is None:
            proc.send_signal(signal.SIGINT)
            proc.wait(timeout=10)

    def request(path, method='GET', body=None, expected=200, headers=None, auth=True):
        hdr = {'Authorization': 'Bearer ' + token} if auth else {}
        if body is not None and not isinstance(body, bytes):
            body = json.dumps(body).encode()
            hdr['Content-Type'] = 'application/json'
        hdr.update(headers or {})
        req = urllib.request.Request(base + '/api/v1/' + path, data=body, headers=hdr, method=method)
        try:
            r = urllib.request.urlopen(req, timeout=10)
            code, payload = r.status, r.read()
        except urllib.error.HTTPError as e:
            code, payload = e.code, e.read()
        assert code == expected, (path, code, payload[:400])
        try:
            return json.loads(payload)
        except (ValueError, UnicodeDecodeError):
            return payload

    def wait_valid(rev):
        for _ in range(100):
            s = request('project')
            if s['valid_revision'] == rev:
                return s
            time.sleep(.1)
        raise AssertionError(s['diagnostics'])

    try:
        start()
        s=wait_valid(1)
        check('New projects default to logical grid',s['scene']['canvas']['grid']['mode']=='logical' and s['scene']['canvas']['grid']['columns']==24)
        check('Logical defaults include 8px spacing and screen margins',s['scene']['canvas']['grid']['gap']==8 and s['scene']['components'][0]['x']==8 and s['scene']['components'][0]['y']==8 and s['scene']['components'][-1]['x']+s['scene']['components'][-1]['width']==1912 and s['scene']['components'][-1]['y']+s['scene']['components'][-1]['height']==454)
        check('New components and weather controls are available',all(k in s['components'] for k in ['calendar.month','clock.analog']) and 'forecast_days' in s['components']['weather.current']['properties'])
        check('Logical files omit pixel component coordinates','\nx = ' not in s['source'] and '[components.cell]' in s['source'])
        # Old files retain exact pixel geometry when loaded; switching creates a backup.
        scene=copy.deepcopy(s['scene']);scene['canvas']['grid'].update(mode='pixel',size=20,fit=False,gap=0)
        changed=request('layout','PUT',{'revision':s['revision'],'scene':scene});s=wait_valid(changed['revision'])
        pixel_source=s['source']
        before=copy.deepcopy(s['scene'])
        scene=copy.deepcopy(before);scene['canvas']['grid'].update(mode='logical',columns=24,rows=6,gap=0)
        changed=request('layout','PUT',{'revision':s['revision'],'scene':scene});s=wait_valid(changed['revision'])
        backups=list((root/'backups').glob('pre-logical-*.zip'))
        with zipfile.ZipFile(backups[0]) as z:
            backup_source=z.read('project.toml').decode()
        check('Pixel to logical conversion backs up original before replacement',len(backups)==1 and backup_source==pixel_source)
        print('CONVERSION',json.dumps([{'id':a['id'],'before':[b[k] for k in ['x','y','width','height']],'after':[a[k] for k in ['x','y','width','height']]} for a,b in zip(s['scene']['components'],before['components']) if any(a[k]!=b[k] for k in ['x','y','width','height'])],ensure_ascii=False))
        for cols,rows in [(48,12),(24,6),(12,3)]:
            scene=copy.deepcopy(s['scene']);scene['canvas']['grid'].update(columns=cols,rows=rows)
            changed=request('layout','PUT',{'revision':s['revision'],'scene':scene});s=wait_valid(changed['revision'])
            check(f'{cols}x{rows} persists cells and renders',all('cell' in c for c in s['scene']['components']) and request('snapshot').startswith(b'\x89PNG'))
        for angle in [90,180,270,0]:
            scene=copy.deepcopy(s['scene']);canvas=scene['canvas'];old=canvas['rotation']
            if old%180!=angle%180:
                canvas['width'],canvas['height']=canvas['height'],canvas['width']
                g=canvas['grid'];g['columns'],g['rows']=g['rows'],g['columns']
                for c in scene['components']:c['x'],c['y'],c['width'],c['height']=c['y'],c['x'],c['height'],c['width']
            canvas['rotation']=angle
            changed=request('layout','PUT',{'revision':s['revision'],'scene':scene});s=wait_valid(changed['revision'])
            check(f'{angle} degree logical preview renders',s['scene']['canvas']['rotation']==angle and request('snapshot').startswith(b'\x89PNG'))
        scene=copy.deepcopy(s['scene']);scene['canvas']['grid']['columns']=0
        request('layout','PUT',{'revision':s['revision'],'scene':scene},expected=422)
        check('Invalid logical dimensions rejected without mutation',request('project')['revision']==s['revision'])
        out=Path('artifacts/v0.9');out.mkdir(parents=True,exist_ok=True)
        for variant,(w,h) in [('nano',(80,40)),('mini',(160,80)),('normal',(320,160)),('large',(480,320))]:
            scene=copy.deepcopy(s['scene']);scene['canvas']['grid'].update(mode='pixel',enabled=False);scene['components']=[]
            for i,key in enumerate(['weather.current','calendar.month','clock.analog']):
                scene['components'].append(dict(id=f'widget-{i}',component=key,x=20+i*620,y=60,width=w,height=h,visible=True,locked=False,opacity=1,variant=variant,props={},bindings={k:'@default' for k in s['components'][key]['inputs']}))
            changed=request('layout','PUT',{'revision':s['revision'],'scene':scene});s=wait_valid(changed['revision'])
            (out/(variant+'.png')).write_bytes(request('snapshot'))
            check(f'{variant} bound widget snapshot generated',not s['diagnostics'])
        request('save','POST',{})
        check('All feature checks keep USB disabled',not request('project')['output']['requested'])
    finally:
        stop()
print(f'{len(checks)} feature checks passed')
