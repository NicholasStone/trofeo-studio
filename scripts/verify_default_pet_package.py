"""Verify default DSH bytes in an independent native App without launching it.

Run from the repository root after CLI/native builds. Uses only source assets,
local acceptance fixtures and the supplied independent bundle; no user data/USB.
"""
from pathlib import Path
import hashlib
import json
import plistlib
import subprocess
import sys

root = Path.cwd()
app = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/usage-rings-native/staging-0.18.4/release/bundle/macos/Trofeo Studio.app').resolve()
cli = Path(sys.argv[2] if len(sys.argv) > 2 else 'target/usage-rings-cli/release/trofeo-studio').resolve()
exe = app / 'Contents/MacOS/trofeo-studio-app'
source = root / 'studio-assets/pets/dsh'
original = root / 'artifacts/dsh-pet-source/dsh-pet/assets/webm'
manifest = json.loads((source / 'manifest.json').read_text())
binaries = {'native': exe.read_bytes(), 'cli': cli.read_bytes()}
assert all(b'thinking_deep' not in binary for binary in binaries.values()), 'Retired runtime action remains embedded'
files = sorted(p for p in source.rglob('*') if p.is_file())
assert len(files) == sum(c['frames'] for c in manifest['clips'].values()) + 2
expected = {'manifest.json', 'NOTICE.txt'} | {f'{action}/{i:03}.png' for action, clip in manifest['clips'].items() for i in range(clip['frames'])}
assert {str(p.relative_to(source)) for p in files} == expected, 'Stale or missing generated frames'
assert {p.name for p in source.iterdir() if p.is_dir()} == set(manifest['clips'])
assert set(manifest['clips']) == {a for pool in manifest['groups'].values() for a in pool}
assert 'thinking_deep' not in manifest['clips']
for file in files:
    data = file.read_bytes()
    for name, binary in binaries.items():
        assert data in binary, (name, file)
for clip in manifest['clips'].values():
    webm = (original / (clip['name'] + '.webm')).read_bytes()
    assert hashlib.sha256(webm).hexdigest() == clip['source_sha256']
    for binary in binaries.values():
        assert webm not in binary
legacy_scripts = sorted((root / 'studio-templates/zen/legacy').glob('*.lua'))
assert len(legacy_scripts) == 8
assert hashlib.sha256((root / 'studio-templates/zen/legacy/subscription-usage-v0181.lua').read_bytes()).hexdigest() == 'c6797d9fda0804fb37b729ed7218bd469a7f18689bf9e5ac81f7e5e02eb503e1'
assert hashlib.sha256((root / 'studio-templates/zen/legacy/pet-native-v0182.lua').read_bytes()).hexdigest() == 'd5be97dbd426caafa9cd84241ce8a7159c8292e8314cb63643735641396fdab6'
for file in [root / 'studio-templates/zen/components/pet.lua', root / 'studio-templates/zen/components/subscription_usage.lua', *sorted((root / 'studio-web/dist').rglob('*'))]:
    if file.is_file():
        for name, binary in binaries.items():
            assert file.read_bytes() in binary, (name, file)
# Old copied Lua keeps its original clock against a separate immutable old pack.
legacy = root / 'studio-assets/pets/dsh-v0171'
legacy_manifest = json.loads((legacy/'manifest.json').read_text())
legacy_frames = sum(c['frames'] for c in legacy_manifest['clips'].values())
assert all(c['fps'] == 12 for c in manifest['clips'].values())
assert len(manifest['clips']) == 25
assert sum(c['frames'] for c in manifest['clips'].values()) == 2866
# 老 22 段逐段保留原时长，音乐段另计，不能用总数掩盖旧片段变化。
for key, clip in legacy_manifest['clips'].items():
    assert manifest['clips'][key]['frames'] == clip['frames']*12//clip['fps']
assert manifest['groups']['music'] == ['idle_sway', 'idle_flute', 'idle_violin']
assert all(manifest['clips'][key]['frames'] == 120 for key in manifest['groups']['music'])
assert all(manifest['clips'][key]['source_duration_ms'] == 10042 for key in manifest['groups']['music'])
assert all(clip['crop'] == [71,0,178,175] for clip in manifest['clips'].values())
assert sum(file.stat().st_size for file in files) <= 96 * 1024**2
legacy_files = sorted(f for f in legacy.rglob('*') if f.is_file())
assert {str(f.relative_to(legacy)) for f in legacy_files} == {'manifest.json','NOTICE.txt'} | {f'{a}/{i:03}.png' for a,c in legacy_manifest['clips'].items() for i in range(c['frames'])}
for f in [*legacy_files,root/'studio-templates/zen/legacy/pet-fit-v0171.lua']:
    for name,binary in binaries.items(): assert f.read_bytes() in binary,(name,str(f))
assert (app / 'Contents/Resources/licenses/DSH-PET-NOTICE.txt').read_bytes() == (root / 'studio-assets/licenses/DSH-PET-NOTICE.txt').read_bytes()
for file in legacy_scripts:
    assert (app / 'Contents/Resources/legacy' / file.name).read_bytes() == file.read_bytes()
info = plistlib.loads((app / 'Contents/Info.plist').read_bytes())
assert info['CFBundleShortVersionString'] == json.loads((root / 'studio-app/package.json').read_text())['version']
verify = subprocess.run(['codesign', '--verify', '--deep', '--strict', '--verbose=2', str(app)], text=True, capture_output=True)
assert verify.returncode == 0, verify.stderr
architecture = subprocess.check_output(['file', str(exe)], text=True).strip()
assert 'arm64' in architecture
size = sum(file.stat().st_size for file in app.rglob('*') if file.is_file())
result = {
    'app': str(app.relative_to(root)), 'version': info['CFBundleShortVersionString'],
    'architecture': architecture, 'bytes': size, 'mib': size / 1024**2,
    'signing': 'ad-hoc', 'notarized': False, 'codesign_verify': verify.stderr.strip(),
    'asset_files': len(files), 'png_frames': sum(file.suffix == '.png' for file in files),
    'asset_bytes': sum(file.stat().st_size for file in files),
    'all_source_assets_found_in_native_executable': True, 'all_source_assets_found_in_cli_executable': True,
    'original_webm_hashes_verified': len(manifest['clips']), 'current_lua_and_frontend_exact_match': True,
    'actions': len(manifest['clips']), 'groups': {k: len(v) for k, v in manifest['groups'].items()},
    'source_commit': manifest['source_commit'], 'original_webm_excluded': True,
    'native_notice_exact_match': True, 'legacy_compatibility_frames': legacy_frames, 'legacy_exact_copies': len(legacy_scripts), 'legacy_exact_bytes_present': True, 'app_launched': False,
}
out = Path(sys.argv[3]) if len(sys.argv) > 3 else root / 'artifacts/codexbar-fit/pet-package'
out.mkdir(parents=True, exist_ok=True)
(out / 'package.json').write_text(json.dumps(result, ensure_ascii=False, indent=2))
print(json.dumps(result, ensure_ascii=False, indent=2))
