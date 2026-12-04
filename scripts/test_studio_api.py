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
        request('project', auth=False, expected=401)
        check('API requires a session', True)
        request('project', headers={'Origin': 'https://example.com'}, expected=403)
        request('project', headers={'Host': 'example.com'}, expected=403)
        check('Cross-site and invalid Host rejected', True)
        s = wait_valid(1)
        check('Zen template and Lua component metadata load', len(s['scene']['components']) == 6 and len(s['components']) == 18 and 'usage.subscription' in s['components'])
        players = request('media/players')
        check('Common media players are allowed and browser sources are not preapproved', len(players['sources']) >= 20 and all(p['built_in'] and p['allowed'] for p in players['sources']) and 'com.google.chrome' not in players['allowed'])
        request('media/players', 'PUT', {'allowed':['never-seen-app']}, expected=422)
        check('Unknown media source cannot be added without playback history', request('media/players') == players)
        player_allowlist = [p for p in players['allowed'] if p != 'spotify']
        request('media/players', 'PUT', {'allowed':player_allowlist})
        check('Media allowlist updates independently of project revision', request('project')['revision'] == s['revision'] and request('project')['media_players']['allowed'] == player_allowlist)
        check('Device location is opt-in and has no stored coordinates', s['location']['status']=='idle' and s['location']['coordinates'] is None)
        request('location/request','POST',expected=409)
        check('CLI does not advertise native location',s['location']['native_available'] is False and s['location']['request_pending'] is False)
        location = request('location','PUT',{'status':'denied','timezone':'Asia/Shanghai','coordinates':None})
        check('Denied location retains system timezone without coordinates', location['status']=='denied' and location['coordinates'] is None and location['system_offset_seconds']==28800)
        request('location','PUT',{'status':'granted','timezone':'Asia/Shanghai','coordinates':{'latitude':91,'longitude':0,'accuracy':10}},expected=422)
        request('location','PUT',{'status':'denied','timezone':'invalid/zone','coordinates':None},expected=422)
        check('Invalid location update is atomic',request('project')['location']==location)
        location = request('location','PUT',{'status':'granted','timezone':'Asia/Shanghai','coordinates':{'latitude':31.230456,'longitude':121.473701,'accuracy':35}})
        check('Location stores only a nearby coordinate',location['coordinates']['latitude']==31.23 and location['coordinates']['longitude']==121.474)
        request('location','PUT',{'status':'idle','timezone':'Asia/Shanghai','coordinates':None})
        check('Clearing location removes persisted coordinates',json.loads((root/'location.json').read_text())['coordinates'] is None)
        png = request('snapshot')
        check('Snapshot is PNG', png.startswith(b'\x89PNG\r\n\x1a\n'))
        scene = copy.deepcopy(s['scene'])
        scene['canvas']['grid'].update(mode='pixel',size=20,fit=False,gap=0)
        scene['components'][0]['x'] = 80
        scene['components'][0]['props']['title'] = 'API 验证'
        changed = request('layout', 'PUT', {'revision': s['revision'], 'scene': scene})
        s = wait_valid(changed['revision'])
        check('Layout edits preserve TOML comments', '# 可以在 Studio' in s['source'] and s['scene']['components'][0]['x'] == 80)
        scene = copy.deepcopy(s['scene'])
        scene['components'][0]['corner_radii'] = [0,12,24,6]
        changed = request('layout', 'PUT', {'revision':s['revision'],'scene':scene})
        s = wait_valid(changed['revision'])
        check('Per-corner radii roundtrip through layout and TOML', s['scene']['components'][0]['corner_radii'] == [0,12,24,6] and 'corner_radii' in s['source'])
        for invalid_radii in [[-1,0,0,0],[4097,0,0,0],[1,2,3]]:
            invalid_scene = copy.deepcopy(s['scene'])
            invalid_scene['components'][0]['corner_radii'] = invalid_radii
            request('layout','PUT',{'revision':s['revision'],'scene':invalid_scene},expected=422)
        check('Invalid corner radii rejected without mutation',request('project')['revision']==s['revision'])
        scene = copy.deepcopy(s['scene'])
        scene['components'][0]['corner_radii'] = None
        changed = request('layout', 'PUT', {'revision':s['revision'],'scene':scene})
        s = wait_valid(changed['revision'])
        check('Reset corners restores omitted theme default', 'corner_radii' not in s['source'] and s['scene']['components'][0].get('corner_radii') is None)

        request('layout', 'PUT', {'revision': 1, 'scene': scene}, expected=409)
        check('Stale revisions cannot overwrite edits', True)
        scene = copy.deepcopy(s['scene'])
        media_meta = s['components']['media.now_playing']
        media = {'id':'now-playing-test','component':'media.now_playing','x':580,'y':300,'width':320,'height':160,'variant':'normal','visible':True,'locked':False,'opacity':1,'props':{},'bindings':{key:'@default' for key in media_meta['inputs']}}
        scene['components'].append(media)
        changed = request('layout', 'PUT', {'revision':s['revision'],'scene':scene})
        s = wait_valid(changed['revision'])
        check('Now Playing component defaults and demo metadata load', media_meta['inputs']['title']['default_binding'] == 'media.title' and s['data']['media.state'] == 'playing' and s['data']['media.title'])
        check('Media input types and PNG rendering work', media_meta['inputs']['position']['unit'] == 'seconds' and request('snapshot').startswith(b'\x89PNG'))
        check('Cover source and enabled gauge color options are exposed', media_meta['inputs']['cover']['default_binding'] == 'media.cover' and s['data']['media.cover'].startswith('data:image/jpeg;base64,') and s['components']['cpu.card']['properties']['auto_color']['default'] is True and s['components']['memory.card']['properties']['auto_color']['default'] is True)
        check('Software display settings have safe defaults', s['display']['brightness']==100 and s['display']['screen_off'] is False and s['display']['schedule']=={'enabled':True,'start_minute':1380,'end_minute':480,'brightness':25} and s['display']['refresh_fps'] is None and s['display']['adaptive_refresh'] is True)
        request('display','POST',{'screen_off':True},expected=403)
        check('USB-disabled service rejects black-screen control', request('project')['display']['screen_off'] is False)
        request('display','POST',{'brightness':65,'schedule':{'start_minute':60,'end_minute':120,'brightness':30},'refresh_fps':5,'adaptive_refresh':False})
        display=request('display','POST',{'schedule':{'enabled':False}})['display']
        check('Panel settings merge without starting USB or resetting the time window',display['schedule']=={'enabled':False,'start_minute':60,'end_minute':120,'brightness':30} and display['effective_brightness']==65 and display['refresh_fps']==5 and display['adaptive_refresh'] is False and request('project')['output']['requested'] is False)
        request('display','POST',{'brightness':10,'schedule':{'start_minute':120,'end_minute':120}},expected=422)
        request('display','POST',{'refresh_fps':31},expected=422)
        check('Invalid schedule and refresh updates are rejected atomically',request('project')['display']==display)
        request('display','POST',{'brightness':100,'schedule':{'enabled':True,'start_minute':1380,'end_minute':480,'brightness':25},'refresh_fps':None,'adaptive_refresh':True})
        check('Project frame rate and default night schedule can be restored',request('project')['display']['refresh_fps'] is None and request('project')['display']['schedule']['brightness']==25)
        hooks=request('agents/hooks?provider=codex')
        check('Hook setup exports a passive configuration for the actual executable',hooks['target']=='~/.codex/hooks.json' and str(binary) in hooks['command'] and 'PermissionRequest' in hooks['config']['hooks'] and 'permissionDecision' not in json.dumps(hooks))
        request('agents/hooks?provider=unknown',expected=422)
        check('Agent component offers provider selection and structured sources',s['components']['agent.card']['properties']['provider']['default']=='自动' and 'Codex' in s['components']['agent.card']['properties']['provider']['options'] and len(s['data']['agents.snapshots'])==5)
        def send_hook(event,extra=None):
            payload={'session_id':'api-hook-check','cwd':'/tmp/demo-project','hook_event_name':event,'tool_name':'Bash','tool_use_id':'tool-1','tool_input':{'command':'PRIVATE_COMMAND','description':'验证 Agent 组件'}}
            payload.update(extra or {})
            r=subprocess.run([str(binary),'agent-hook','--provider','claude','--data-dir',str(root)],input=json.dumps(payload).encode(),capture_output=True,timeout=3)
            assert r.returncode==0 and r.stdout==b'' and r.stderr==b'',r.stderr
        def wait_agent(status):
            for _ in range(60):
                state=request('project')
                if state['data'].get('agents.claude.status')==status:return state
                time.sleep(.1)
            raise AssertionError(state['data'].get('agents.claude.status'))
        request('mode','POST',{'demo':False})
        send_hook('UserPromptSubmit',{'prompt':'验证 Hook 状态'})
        send_hook('PreToolUse')
        send_hook('PermissionRequest')
        hook_state=wait_agent('等待授权')['data']
        check('Hook events reach the live data source and request attention',hook_state['agents.claude.source']=='Hook' and hook_state['agents.claude.needs_attention'] is True and hook_state['agents.claude.project']=='demo-project' and '验证 Agent 组件' in hook_state['agents.claude.detail'])
        records=list((root/'agent-hooks/claude').glob('*.json'))
        check('Hook persistence excludes raw commands and writes only local state',len(records)==1 and 'PRIVATE_COMMAND' not in records[0].read_text())
        send_hook('PostToolUse');wait_agent('处理中');send_hook('Stop',{'last_assistant_message':'验证完成'});hook_state=wait_agent('已完成')['data']
        check('Tool completion and stop clear authorization attention',not hook_state['agents.claude.needs_attention'] and hook_state['agents.claude.activity']=='验证完成')
        request('mode','POST',{'demo':True})
        check('New blackout timer is disabled for existing preferences',request('project')['display']['off_schedule']=={'enabled':False,'start_minute':1380,'end_minute':480})
        # Both timers cover the current local minute, including midnight: blackout wins.
        local=time.localtime(); minute=local.tm_hour*60+local.tm_min
        window_start=(minute-1)%1440; window_end=(minute+2)%1440
        d=request('display','POST',{'schedule':{'enabled':True,'start_minute':window_start,'end_minute':window_end},'off_schedule':{'enabled':True,'start_minute':window_start,'end_minute':window_end}})['display']
        check('Overlapping active timers report blackout without claiming USB or changing manual black',d['off_schedule_active'] and d['schedule_active'] and d['effective_screen_off'] and d['effective_brightness']==0 and not d['screen_off'] and not request('project')['output']['requested'])
        request('display','POST',{'brightness':10,'off_schedule':{'start_minute':window_end,'end_minute':window_end}},expected=422)
        request('display','POST',{'off_schedule':{'enabled':'yes'}},expected=422)
        request('display','POST',{'off_schedule':{'end_minute':1440}},expected=422)
        check('Invalid blackout updates are atomic',request('project')['display']==d)
        d=request('display','POST',{'off_schedule':{'enabled':False}})['display']
        check('Disabling blackout resumes active scheduled brightness and preserves its window',not d['effective_screen_off'] and d['effective_brightness']==25 and d['off_schedule']=={'enabled':False,'start_minute':window_start,'end_minute':window_end})
        request('display','POST',{'schedule':{'enabled':True,'start_minute':1380,'end_minute':480},'off_schedule':{'enabled':True,'start_minute':0,'end_minute':420}})
        scene=copy.deepcopy(s['scene'])
        weather_meta=s['components']['weather.current']
        scene['components'].append({'id':'weather-test','component':'weather.current','x':960,'y':300,'width':320,'height':160,'variant':'normal','visible':True,'locked':False,'opacity':1,'props':{'city':'上海'},'bindings':{'weather':'@default'}})
        clock=next(c for c in scene['components'] if c['component']=='clock.card')
        clock['props']['inline']=True
        changed=request('layout','PUT',{'revision':s['revision'],'scene':scene})
        s=wait_valid(changed['revision'])
        check('Weather city defaults and simulated values are available',weather_meta['properties']['city']['default']=='上海' and s['data']['weather.locations'][0]['city']=='上海' and s['data']['weather.locations'][0]['temperature']==18)
        check('Inline clock is optional and persists',s['components']['clock.card']['properties']['inline']['default'] is False and next(c for c in s['scene']['components'] if c['component']=='clock.card')['props']['inline'] is True)

        scene = copy.deepcopy(s['scene'])
        scene['components'][0].update(x=83, y=21, width=317, height=159, variant='normal', background='#00000000', opacity=.5)
        scene['components'][1].update(x=80, y=20)
        changed = request('layout', 'PUT', {'revision': s['revision'], 'scene': scene})
        s = wait_valid(changed['revision'])
        c = s['scene']['components'][0]
        check('Grid geometry snaps through API', (c['x'],c['y'],c['width'],c['height']) == (80,20,320,160))
        check('Overlapping rectangles and common styles roundtrip', c['background'] == '#00000000' and c['opacity'] == .5 and c['variant'] == 'normal' and s['scene']['components'][1]['x'] == 80)
        check('All components expose four size presets', all(set(m['sizes']) == {'nano','mini','normal','large'} for m in s['components'].values()))
        scene = copy.deepcopy(s['scene'])
        scene['canvas']['grid'].update(size=80, gap=12)
        scene['components'][0].update(x=1830, y=440, width=500, height=100)
        changed = request('layout', 'PUT', {'revision': s['revision'], 'scene': scene})
        s = wait_valid(changed['revision'])
        c = s['scene']['components'][0]
        check('Grid cell gutters and edge bounds roundtrip', (c['x'],c['y'],c['width'],c['height']) == (1380,368,540,80) and s['scene']['canvas']['grid']['gap'] == 12 and 'gap = 12' in s['source'])
        for size in [160, 37]:
            scene = copy.deepcopy(s['scene'])
            scene['canvas']['grid'].update(size=size, gap=8)
            changed = request('layout', 'PUT', {'revision': s['revision'], 'scene': scene})
            s = wait_valid(changed['revision'])
            check('Grid density %spx accepts custom gap' % size, s['scene']['canvas']['grid'] == {'mode':'pixel','columns':24,'rows':6,'enabled':True,'size':size,'gap':8,'fit':False})
        scene = copy.deepcopy(s['scene'])
        scene['canvas']['grid'].update(size=80, gap=0, fit=True)
        scene['components'][0].update(x=1919, y=461, width=80, height=80)
        scene['components'][0]['bindings'].update(usage='@default', cores='@default')
        changed = request('layout', 'PUT', {'revision': s['revision'], 'scene': scene})
        s = wait_valid(changed['revision'])
        c = s['scene']['components'][0]
        check('Fitted grid reaches right and bottom pixel', (c['x'],c['y'],c['width'],c['height']) == (1840,385,80,77) and 'fit = true' in s['source'])
        check('Default bindings are exposed and persisted', c['bindings']['usage'] == '@default' and s['components']['cpu.card']['inputs']['usage']['default_binding'] == 'system.cpu.usage_percent')
        scene = copy.deepcopy(s['scene'])
        scene['canvas']['grid'].update(size=0, gap=100)
        request('layout', 'PUT', {'revision': s['revision'], 'scene': scene}, expected=422)
        check('Invalid grid configuration rejected without mutation', request('project')['revision'] == s['revision'])
        request('save', 'POST')
        request('apply', 'POST', {'revision': s['revision']})
        applied = s['revision']
        for _ in range(100):
            s = request('project')
            if s['applied_revision'] == applied:
                break
            time.sleep(.1)
        check('Validated draft becomes applied version', s['applied_revision'] == applied)
        good = copy.deepcopy(s)
        scripts = dict(s['scripts'])
        scripts['runaway.lua'] = 'while true do end'
        revision = request('project', 'PUT', {'revision': s['revision'], 'source': s['source'], 'scripts': scripts})['revision']
        for _ in range(100):
            s = request('project')
            if s['diagnostics'] and s['valid_revision'] is None:
                break
            time.sleep(.1)
        check('Runaway Lua is interrupted with a diagnostic', any('budget' in d for d in s['diagnostics']))
        check('Invalid draft leaves applied version intact', s['applied_revision'] == applied)
        request('apply', 'POST', {'revision': revision}, expected=422)
        request('output', 'POST', {'enabled': True}, expected=403)
        check('USB-disabled test process cannot claim hardware', True)
        restored = request('project', 'PUT', {'revision': revision, 'source': good['source'], 'scripts': good['scripts']})['revision']
        s = wait_valid(restored)
        request('save', 'POST')
        bundle = request('export')
        with zipfile.ZipFile(io.BytesIO(bundle)) as z:
            check('Export includes configuration and scripts', 'project.toml' in z.namelist() and 'components/cpu.lua' in z.namelist())
        bad = io.BytesIO()
        with zipfile.ZipFile(bad, 'w') as z:
            z.writestr('../escape.lua', 'return {}')
        request('import?revision=' + str(restored), 'POST', bad.getvalue(), expected=422)
        check('Archive path traversal rejected', True)
        source = s['source'].replace('API 验证', '恢复验证')
        latest = request('project', 'PUT', {'revision': restored, 'source': source, 'scripts': s['scripts']})['revision']
        wait_valid(latest)
        for _ in range(100):
            path = root / 'draft.zip'
            if path.exists():
                with zipfile.ZipFile(path) as z:
                    if '恢复验证' in z.read('project.toml').decode():
                        break
            time.sleep(.1)
        stop()
        check('Graceful shutdown removes service discovery file', not (root / 'instance.json').exists())
        start()
        s = wait_valid(1)
        check('Unsaved draft recovered after restart', '恢复验证' in s['source'])
        check('Applied snapshot restored independently', s['applied_revision'] is not None)
        check('Location choice survives restart without restoring cleared coordinates',s['location']['status']=='idle' and s['location']['coordinates'] is None and s['location']['timezone']=='Asia/Shanghai')
        check('Media allowlist survives restart', s['media_players']['allowed'] == player_allowlist)
        check('Panel control preferences survive restart independently of project edits',s['display']['schedule']=={'enabled':True,'start_minute':1380,'end_minute':480,'brightness':25} and s['display']['off_schedule']=={'enabled':True,'start_minute':0,'end_minute':420} and s['display']['refresh_fps'] is None and s['display']['adaptive_refresh'] is True)
    finally:
        stop()
        log.close()

print(f'{len(checks)} checks passed')
