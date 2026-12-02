"""Opt-in real-engine keepalive test. No App restart or real project/display writes.

Default is a read-only plan. --run pauses current output, tests a temporary Studio
for 10s manual + 10s scheduled black, then releases USB and restores the App.
"""
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request


def client(data_dir):
    info = json.loads((data_dir / 'instance.json').read_text())
    url = urllib.parse.urlsplit(info['url'])
    base = f'{url.scheme}://{url.netloc}/api/v1/'
    token = urllib.parse.parse_qs(url.fragment)['token'][0]
    def api(path, body=None):
        headers = {'Authorization': 'Bearer ' + token}
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            headers['Content-Type'] = 'application/json'
        return json.load(urllib.request.urlopen(urllib.request.Request(base + path, data=data, headers=headers), timeout=5))
    return api


def receipt(state):
    return {k: state[k] for k in ['output', 'display', 'revision', 'saved_revision', 'applied_revision']}


primary = client(Path.home() / 'Library/Application Support/Trofeo Studio')
before = primary('project')
print(json.dumps({'before': receipt(before), 'plan': 'Pause USB only; temporary Studio tests manual black 10s and scheduled black 10s using the fixed production engine; stop it and restore original output. No App restart or real project/display writes.'}, ensure_ascii=False, indent=2), flush=True)
if '--run' not in sys.argv[1:]:
    print('Read-only plan; --run requires hardware test authorization.')
    sys.exit(0)

out = Path('artifacts/blackout')
out.mkdir(parents=True, exist_ok=True)
binary = Path('target/debug/trofeo-studio').resolve()
samples = []
with tempfile.TemporaryDirectory(prefix='trofeo-blackout-live-') as tmp:
    root = Path(tmp)
    with (root / 'server.log').open('w') as log:
        proc = subprocess.Popen([str(binary), 'serve', '--data-dir', str(root), '--demo'], stdout=log, stderr=log, env=dict(os.environ, TROFEO_AGENT_HOME=str(root/'empty-home')))
        paused = False
        try:
            for _ in range(100):
                if proc.poll() is not None:
                    raise RuntimeError('Isolated Studio exited before test; original output was untouched')
                if (root / 'instance.json').exists():
                    break
                time.sleep(.1)
            else:
                raise RuntimeError('Isolated Studio startup timed out; original output was untouched')
            test = client(root)
            assert not test('project')['output']['requested']
            primary('output', {'enabled': False})
            paused = True
            for _ in range(100):
                if primary('project')['output']['status'] == '已停止':
                    break
                time.sleep(.1)
            else:
                raise RuntimeError('App did not release output; test did not enable USB')
            started = time.monotonic()
            for mode in ['manual', 'scheduled']:
                if mode == 'manual':
                    test('display', {'screen_off': True})
                else:
                    now = time.localtime(); minute = now.tm_hour*60 + now.tm_min
                    test('display', {'screen_off': False, 'off_schedule': {'enabled': True, 'start_minute': (minute-1)%1440, 'end_minute': (minute+3)%1440}})
                deadline = time.monotonic() + 10
                while time.monotonic() < deadline:
                    state = test('project')
                    assert state['display']['effective_screen_off']
                    status = state['output']['status']
                    assert not status.startswith(('断线', '连接失败', '黑屏初始化失败')), status
                    samples.append({'elapsed': round(time.monotonic()-started, 3), 'mode': mode, 'output': state['output']})
                    time.sleep(.25)
                assert state['output']['status'] == ('已黑屏（背光仍开启）' if mode == 'manual' else '定时黑屏（背光仍开启）')
                print(f'{mode}: 10s with black output state', flush=True)
        finally:
            if proc.poll() is None:
                proc.send_signal(signal.SIGINT)
                proc.wait(timeout=10)
            if paused:
                primary('output', {'enabled': before['output']['requested']})
                for _ in range(100):
                    after = primary('project')
                    if after['output'] == before['output']:
                        break
                    time.sleep(.1)
                (out / 'live-result.json').write_text(json.dumps({'before': receipt(before), 'after': receipt(after), 'samples': samples}, ensure_ascii=False, indent=2)+'\n')
                assert after['output'] == before['output'], 'Original output did not resume'
                assert all(after[k] == before[k] for k in ['revision', 'saved_revision', 'applied_revision', 'display']), 'Project/display state changed during test'
                print('Original App output and project/display state restored and verified.', flush=True)
print('Production engine USB test completed; visual result requires observer confirmation.')
