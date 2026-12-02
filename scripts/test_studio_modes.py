"""Runtime mode integration checks. Uses an isolated directory and --no-usb."""
import base64
import json
import os
from pathlib import Path
import signal
import socket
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

def check(name, value):
    assert value, name
    checks.append(name)
    print('PASS', name, flush=True)

def wait(predicate):
    for _ in range(150):
        if predicate():
            return
        time.sleep(.05)
    raise AssertionError('Mode transition timed out')

with tempfile.TemporaryDirectory(prefix='trofeo-modes-') as tmp:
    root = Path(tmp)
    proc = None
    websocket = None
    log = (root / 'engine.log').open('w')
    env = dict(os.environ, TROFEO_AGENT_HOME=str(root / 'empty-agents'))
    for provider in ['KIMI', 'CODEX', 'CLAUDE', 'CURSOR', 'DSH']:
        env.pop('TROFEO_' + provider + '_SESSIONS', None)

    def start(*args):
        global proc, base, token, info
        proc = subprocess.Popen([str(binary), 'serve', '--data-dir', str(root), '--demo', '--no-usb', *args], stdout=log, stderr=log, env=env)
        wait(lambda: (root / 'instance.json').exists() or proc.poll() is not None)
        assert proc.poll() is None, (root / 'engine.log').read_text()
        info = json.loads((root / 'instance.json').read_text())
        if info['url']:
            url = urllib.parse.urlsplit(info['url'])
            base = f'{url.scheme}://{url.netloc}'
            token = urllib.parse.parse_qs(url.fragment)['token'][0]

    def stop():
        proc.send_signal(signal.SIGINT)
        proc.wait(timeout=10)
        assert proc.returncode == 0

    def request(path, body=None, expected=200, method=None):
        headers = {'Authorization': 'Bearer ' + token}
        if body is not None:
            headers['Content-Type'] = 'application/json'
        req = urllib.request.Request(base + '/api/v1/' + path, data=None if body is None else json.dumps(body).encode(), headers=headers, method=method)
        try:
            response = urllib.request.urlopen(req, timeout=5)
        except urllib.error.HTTPError as error:
            response = error
        assert response.code == expected, (path, response.code, response.read())
        return json.load(response) if expected == 200 else None

    try:
        start('--mode', 'webserver')
        wait(lambda: request('project')['valid_revision'] is not None)
        state = request('project')
        check('CLI webserver has HTTP and no Studio window host', state['runtime']['mode'] == 'webserver' and not state['runtime']['studio_available'])
        request('runtime', {'mode': 'studio'}, 422)
        request('runtime', {'mode': 'unknown'}, 422)
        check('Unsupported and invalid modes leave the engine unchanged', request('project')['runtime']['mode'] == 'webserver')
        request('apply', {'revision': state['revision']})
        wait(lambda: request('project')['applied_revision'] == state['revision'])
        scripts = state['scripts'].copy()
        scripts['text.lua'] += '\n-- un-applied draft retained across modes\n'
        revision = request('project', {'revision': state['revision'], 'source': state['source'], 'scripts': scripts}, method='PUT')['revision']
        wait(lambda: request('project')['valid_revision'] == revision)
        applied = (root / 'applied.zip').read_bytes()
        url = urllib.parse.urlsplit(base)
        websocket = socket.create_connection((url.hostname, url.port), timeout=3)
        key = base64.b64encode(os.urandom(16)).decode()
        websocket.sendall((f'GET /api/v1/frames HTTP/1.1\r\nHost: {url.netloc}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {key}\r\nAuthorization: Bearer {token}\r\n\r\n').encode())
        check('Real preview WebSocket is connected before shutdown', b'101 Switching Protocols' in websocket.recv(4096))
        request('runtime', {'mode': 'simple'})
        wait(lambda: json.loads((root / 'instance.json').read_text())['mode'] == 'simple')
        check('Simple mode keeps the same backend process', proc.poll() is None and json.loads((root / 'instance.json').read_text())['pid'] == info['pid'])
        check('Simple discovery has no HTTP URL or address', json.loads((root / 'instance.json').read_text())['url'] is None and json.loads((root / 'instance.json').read_text())['address'] is None)
        probe = socket.socket()
        probe.settimeout(1)
        check('HTTP listener is actually closed', probe.connect_ex((url.hostname, url.port)) != 0)
        probe.close()
        websocket.settimeout(3)
        while websocket.recv(65536):
            pass
        websocket.close()
        websocket = None
        check('Active preview connection is actually released', True)
        with zipfile.ZipFile(root / 'draft.zip') as archive:
            check('Un-applied draft is captured before closing the editor', archive.read('components/text.lua').decode() == scripts['text.lua'])
        check('Playback snapshot is unchanged', applied == (root / 'applied.zip').read_bytes())
        stop()
        check('Graceful exit works with HTTP disabled', not (root / 'instance.json').exists())
        start()
        check('Selected simple mode survives restart', info['mode'] == 'simple' and info['url'] is None)
        stop()
        start('--mode', 'webserver')
        wait(lambda: request('project')['valid_revision'] is not None)
        state = request('project')
        check('CLI override returns to browser mode with pending draft intact', state['runtime']['mode'] == 'webserver' and state['scripts']['text.lua'] == scripts['text.lua'])
        check('USB-disabled processes never request hardware across modes', not state['output']['requested'])
        stop()
        fresh = root / 'first-headless'
        proc = subprocess.Popen([str(binary), 'serve', '--mode', 'simple', '--data-dir', str(fresh), '--demo', '--no-usb'], stdout=log, stderr=log, env=env)
        wait(lambda: (fresh / 'instance.json').exists() or proc.poll() is not None)
        check('First simple run creates valid playback without HTTP', proc.poll() is None and (fresh / 'applied.zip').exists() and json.loads((fresh / 'instance.json').read_text())['url'] is None)
        stop()
    finally:
        if websocket:
            websocket.close()
        if proc and proc.poll() is None:
            proc.send_signal(signal.SIGINT)
            proc.wait(timeout=10)
        log.close()

print(f'{len(checks)} mode checks passed')
