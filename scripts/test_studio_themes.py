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
        start();s=wait_valid(1)
        check('UI defaults follow system independently of project',s['ui']=={'appearance':'system','light_palette':'macos-light','dark_palette':'macos-dark'})
        original=copy.deepcopy(s['scene']['components']);project_source=s['source']
        settings={'appearance':'light','light_palette':'catppuccin-latte','dark_palette':'dracula'}
        request('ui','PUT',settings)
        check('UI settings persist without editing LCD project',json.loads((root/'ui.json').read_text())==settings and request('project')['source']==project_source)
        request('ui','PUT',dict(settings,light_palette='dracula'),expected=422)
        request('ui','PUT',dict(settings,appearance='unknown'),expected=422)
        check('Invalid UI updates leave saved settings intact',request('ui')==settings)
        palettes=json.loads(Path('studio-assets/themes/palettes.json').read_text())
        out=Path('artifacts/v0.10');out.mkdir(parents=True,exist_ok=True)
        for p in palettes:
            for style in ['macos','metro']:
                scene=copy.deepcopy(s['scene']);scene['theme']={'palette':p['id'],'style':style}
                changed=request('layout','PUT',{'revision':s['revision'],'scene':scene});s=wait_valid(changed['revision'])
                check(p['id']+' '+style+' preserves layout/bindings and renders',s['scene']['components']==original and not s['diagnostics'])
                if (p['id'],style) in [('macos-dark','macos'),('macos-light','macos'),('dracula','macos'),('dracula','metro')]:
                    (out/(p['id']+'-'+style+'.png')).write_bytes(request('snapshot'))
        scene=copy.deepcopy(s['scene']);scene['theme']['palette']='unknown'
        request('layout','PUT',{'revision':s['revision'],'scene':scene},expected=422)
        check('Invalid project palette rejected atomically',request('project')['revision']==s['revision'])
        # Restart with a new local port: UI preferences must survive in ui.json.
        stop();start();s=wait_valid(1)
        check('UI palette preferences survive server restart',s['ui']==settings)
        check('Themes never start physical output',not s['output']['requested'])
    finally:stop()
print(f'{len(checks)} theme checks passed')
