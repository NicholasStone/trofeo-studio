"""Passive hook CLI checks; all homes/config exports are isolated in /tmp."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/debug/trofeo-studio').resolve()
checks = 0
with tempfile.TemporaryDirectory(prefix='trofeo-hooks-') as tmp:
    root = Path(tmp)
    env = dict(os.environ, TROFEO_AGENT_HOME=str(root / 'home'))
    for provider in ['codex', 'claude', 'kimi', 'cursor', 'dsh']:
        for event, expected, extra in [
            ('SessionStart', 'idle', {}),
            ('UserPromptSubmit', 'thinking', {'prompt': '测试接入'}),
            ('PreToolUse', 'running', {'tool_input': {'description': '验证状态', 'command': 'PRIVATE_COMMAND'}}),
            ('PermissionRequest', 'reviewing' if provider == 'codex' else 'waiting_approval', {}),
            ('PermissionRequest', 'waiting_approval', {'requires_user_input': True}),
            ('PostToolUse', 'thinking', {}),
            ('Elicitation', 'waiting_input', {}),
            ('ElicitationResult', 'thinking', {}),
            ('Stop', 'completed', {}),
            ('SessionEnd', 'offline', {}),
        ]:
            payload = dict(session_id='isolated', hook_event_name=event, cwd='/tmp/demo', tool_name='Bash', tool_use_id='one', **extra)
            result = subprocess.run([str(binary), 'agent-hook', '--provider', provider, '--data-dir', str(root)], input=json.dumps(payload).encode(), capture_output=True, env=env, timeout=3)
            assert result.returncode == 0 and not result.stdout and not result.stderr, result.stderr
            record = next((root / 'agent-hooks' / provider).glob('*.json')).read_text()
            session = json.loads(record)['session']
            waits = [v['state'] for v in session['waits'].values()]
            state = waits[0] if waits else ('running' if session['tools'] else session['phase'])
            assert state == expected, (provider, event, state, expected)
            assert 'PRIVATE_COMMAND' not in record
            checks += 1
    for provider in ['codex', 'claude']:
        result = subprocess.run([str(binary), 'agent-hooks-config', '--provider', provider, '--data-dir', str(root)], capture_output=True, env=env, check=True)
        path = root / (provider + '-hooks-review.json')
        path.write_bytes(result.stdout)
        config = json.loads(path.read_text())
        assert 'PermissionRequest' in config['hooks'] and 'PostToolUse' in config['hooks']
        assert str(binary) in result.stdout.decode() and 'permissionDecision' not in result.stdout.decode()
        assert not (root / 'home' / ('.codex/hooks.json' if provider == 'codex' else '.claude/settings.json')).exists()
        checks += 1
    result = subprocess.run([str(binary), 'agent-hook', '--data-dir', str(root)], input=b'{bad-json', capture_output=True, env=env)
    assert result.returncode == 0 and not result.stdout and result.stderr
    checks += 1
print(f'{checks} isolated hook checks passed')
