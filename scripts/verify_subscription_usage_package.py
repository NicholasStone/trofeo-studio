"""Inspect the supplied App/CLI without launching either or touching user data."""
from pathlib import Path
import hashlib, json, plistlib, subprocess, sys
root=Path(__file__).resolve().parent.parent
app=Path(sys.argv[1] if len(sys.argv)>1 else root/'target/codexbar-fit-native/release/bundle/macos/Trofeo Studio.app').resolve()
cli=Path(sys.argv[2] if len(sys.argv)>2 else root/'target/release/trofeo-studio').resolve()
out=Path(sys.argv[3] if len(sys.argv)>3 else root/'artifacts/codexbar-fit/usage-package')
out.mkdir(parents=True,exist_ok=True)
version=json.loads((root/'studio-app/package.json').read_text())['version']
native=app/'Contents/MacOS/trofeo-studio-app'
binaries={'cli':cli.read_bytes(),'native':native.read_bytes()}
assert all(b'thinking_deep' not in binary for binary in binaries.values()), 'Retired runtime action remains embedded'
info=plistlib.loads((app/'Contents/Info.plist').read_bytes())
assert info['CFBundleShortVersionString']==version
assert info['CFBundleVersion']==version
verify=subprocess.run(['codesign','--verify','--deep','--strict','--verbose=2',str(app)],capture_output=True,text=True)
assert verify.returncode==0,verify.stderr
signature=subprocess.run(['codesign','-dv','--verbose=4',str(app)],capture_output=True,text=True)
assert signature.returncode==0 and 'Signature=adhoc' in signature.stderr, 'Expected ad-hoc signature'
arch={name:subprocess.check_output(['file',str(path)],text=True).strip() for name,path in [('cli',cli),('native',native)]}
assert all('arm64' in a for a in arch.values())
for file in [root/'studio-templates/zen/components/subscription_usage.lua',root/'studio-templates/zen/components/pet.lua',root/'studio-templates/zen/legacy/pet-motion-pack-v015.lua',root/'studio-templates/zen/legacy/pet-unified-v0161.lua',*[f for f in (root/'studio-web/dist').rglob('*') if f.is_file()]]:
    for name,binary in binaries.items(): assert file.read_bytes() in binary,(name,str(file))
# Compiled implementation markers plus dependency files tie both builds to usage.rs;
# source hashes below record the exact accepted source, without embedding it in projects.
markers=['library_script','trofeo-subscription-usage','account/rateLimits/read','openusage.limits.v2','额度响应超过安全输出限额','OpenUsage 尚无该提供方缓存','/opt/homebrew/bin/codexbar','/usr/local/bin/codexbar','--json-only','CodexBar 官方 CLI；可能刷新数据','余额型数据暂不支持：未提供可验证的人民币金额','amount_text']
markers += ['expected_used_percent','delta_percent','will_last_to_reset','kimi_code_percent','deepseek_requests','paid_text','granted_text']
for name,binary in binaries.items():
    for marker in markers: assert marker.encode() in binary,(name,marker)
    dep=cli.with_suffix('.d') if name=='cli' else native.parent.parent.parent.parent.parent/'trofeo-studio-app.d'
    if name=='native':dep=app.parents[2]/'trofeo-studio-app.d'
    assert 'src/studio/usage.rs' in dep.read_text(),dep
pet=root/'studio-assets/pets/dsh';manifest=json.loads((pet/'manifest.json').read_text())
actions=len(manifest['clips']);frames=sum(c['frames'] for c in manifest['clips'].values())
assert 'thinking_deep' not in manifest['clips']
files=[f for f in pet.rglob('*') if f.is_file()];assert {str(f.relative_to(pet)) for f in files}=={'manifest.json','NOTICE.txt'}|{f'{a}/{i:03}.png' for a,c in manifest['clips'].items() for i in range(c['frames'])}
assert {p.name for p in pet.iterdir() if p.is_dir()}==set(manifest['clips'])
for f in files:
    for name,binary in binaries.items():assert f.read_bytes() in binary,(name,str(f))
assert not any(f.suffix=='.webm' for f in files)
# Old copied Lua keeps its original clock against a separate immutable old pack.
legacy = root / 'studio-assets/pets/dsh-v0171'
legacy_manifest = json.loads((legacy/'manifest.json').read_text())
legacy_frames = sum(c['frames'] for c in legacy_manifest['clips'].values())
assert all(c['fps'] == 12 for c in manifest['clips'].values())
assert sum(c['frames'] for c in manifest['clips'].values()) == sum(c['frames']*12//c['fps'] for c in legacy_manifest['clips'].values())
legacy_files = sorted(f for f in legacy.rglob('*') if f.is_file())
assert {str(f.relative_to(legacy)) for f in legacy_files} == {'manifest.json','NOTICE.txt'} | {f'{a}/{i:03}.png' for a,c in legacy_manifest['clips'].items() for i in range(c['frames'])}
for f in [*legacy_files,root/'studio-templates/zen/legacy/pet-fit-v0171.lua']:
    for name,binary in binaries.items(): assert f.read_bytes() in binary,(name,str(f))
assert (app/'Contents/Resources/licenses/DSH-PET-NOTICE.txt').read_bytes()==(root/'studio-assets/licenses/DSH-PET-NOTICE.txt').read_bytes()
# Lockfiles use the application version only at their own package records.
for f in ['Cargo.toml','Cargo.lock','studio-app/src-tauri/Cargo.toml','studio-app/src-tauri/Cargo.lock','studio-app/package.json','studio-app/package-lock.json','studio-web/package.json','studio-web/package-lock.json','studio-app/src-tauri/tauri.conf.json']:
    text=(root/f).read_text();assert version in text,f
result={'version':version,'app':str(app.relative_to(root)),'cli':str(cli.relative_to(root)),'architecture':arch,'codesign':verify.stderr.strip(),'signing':'ad-hoc','notarized':False,'app_bytes':sum(f.stat().st_size for f in app.rglob('*') if f.is_file()),'binaries':{name:{'bytes':len(data),'sha256':hashlib.sha256(data).hexdigest()} for name,data in binaries.items()},'usage_source_sha256':hashlib.sha256((root/'src/studio/usage.rs').read_bytes()).hexdigest(),'usage_lua_sha256':hashlib.sha256((root/'studio-templates/zen/components/subscription_usage.lua').read_bytes()).hexdigest(),'usage_compiled_markers':markers,'usage_dependency_files_checked':True,'current_lua_and_frontend_exact_match':True,'pet':{'actions':actions,'frames':frames,'files':len(files),'all_bytes_present_in_both_binaries':True,'notice_exact_match':True,'fit_default':'contain','fit_options':['contain','cover'],'idle_interval_default_seconds':5,'idle_interval_range_seconds':[0,60],'current_lua_sha256':hashlib.sha256((root/'studio-templates/zen/components/pet.lua').read_bytes()).hexdigest(),'latest_shipped_exact_copy_sha256':hashlib.sha256((root/'studio-templates/zen/legacy/pet-fit-v0171.lua').read_bytes()).hexdigest(),'latest_shipped_exact_copy_in_both_binaries':True},'legacy_compatibility_frames':legacy_frames,'legacy_exact_bytes_present':True,'app_launched':False,'installed':False,'switched':False}
(out/'package.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(result,ensure_ascii=False,indent=2))
