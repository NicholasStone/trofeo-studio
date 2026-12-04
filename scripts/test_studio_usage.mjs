// Subscription usage acceptance: isolated profiles/data only; never discovers a live instance.
import {spawn, spawnSync} from 'node:child_process';
import {mkdtemp, mkdir, readFile, writeFile, rm, cp} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const binary = path.resolve(process.argv[2] || 'target/release/trofeo-studio');
const root = await mkdtemp(path.join(tmpdir(), 'trofeo-usage-'));
const data = path.join(root, 'data'), project = path.join(root, 'legacy'), out = path.resolve(process.env.TROFEO_TEST_OUTPUT||'artifacts/subscription-usage/chrome');
await mkdir(out, {recursive:true});
await cp('studio-templates/zen', project, {recursive:true});
// Model a pre-v0.16 project; the new on-disk template file is intentionally absent.
await rm(path.join(project,'components/subscription_usage.lua'));
const existingLua='return {api_version=1,id="custom.guard",name="原有脚本",render=function(c) return {} end}';
await writeFile(path.join(project,'components/subscription_usage.lua'),existingLua);
const originalProject = await readFile(path.join(project,'project.toml'));
const originalPet = await readFile(path.join(project,'components/pet.lua'));
const checks=[], errors=[], consoleErrors=[];
let chromeSpawnError=null,chromeStdout='';
let engine, chrome, ws, info, base, token, chromeLog='', engineLog='', send, evaluate, pageLoaded=false;
const delay = ms => new Promise(r=>setTimeout(r,ms));
const check = (name,value) => {assert.ok(value,name);checks.push(name);console.log('PASS',name);};
async function until(fn) {for(let i=0;i<400;i++){if(await fn())return;await delay(50);}throw new Error('Subscription usage acceptance timed out');}
async function api(route,method='GET',body,status=200) {
 const form=body instanceof FormData;
 const r=await fetch(base+'/api/v1/'+route,{method,headers:{authorization:'Bearer '+token,...(body&&!form?{'content-type':'application/json'}:{})},body:body===undefined?undefined:form?body:JSON.stringify(body)});
 const text=await r.text();assert.equal(r.status,status,route+': '+text.slice(0,200));return text?JSON.parse(text):null;
}
async function valid(){await until(async()=>{const p=await api('project');return p.valid_revision===p.revision;});return api('project');}
async function start(initial=false) {
 const env={...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agents')};
 for(const p of ['KIMI','CODEX','CLAUDE','CURSOR','DSH'])delete env['TROFEO_'+p+'_SESSIONS'];
 engine=spawn(binary,['serve','--data-dir',data,'--mode','webserver','--demo','--no-usb',...(initial?['--project',project]:[])],{env,cwd:root,stdio:['ignore','ignore','pipe']});
 engine.stderr.on('data',b=>engineLog+=b);
 await until(async()=>{
  if(engine.exitCode!==null)throw new Error(engineLog);
  const f=path.join(data,'instance.json');if(!existsSync(f))return false;
  const text=await readFile(f,'utf8');if(!text)return false;
  info=JSON.parse(text);return info.pid===engine.pid;
 });
 const u=new URL(info.url);base=u.origin;token=new URLSearchParams(u.hash.slice(1)).get('token');await valid();
}
async function stop(){if(engine&&engine.exitCode===null&&engine.signalCode===null){const done=new Promise(r=>engine.once('exit',r));engine.kill('SIGINT');await done;}}
async function navigate(){const url=new URL(info.url);url.searchParams.set('acceptance_nav',String(Date.now()));pageLoaded=false;await send('Page.navigate',{url:url.href});await until(()=>pageLoaded);await until(()=>evaluate(`Array.from(document.querySelectorAll('.component-tile')).some(b=>b.textContent.includes('usage.subscription'))`));}
async function saveApply(){const p=await valid();await api('save','POST');await api('apply','POST',{revision:p.revision});await until(async()=>(await api('project')).applied_revision===p.revision);await until(async()=>!!(await api('project')).frame_seq);}
async function snapshot(name){const r=await fetch(base+'/api/v1/snapshot',{headers:{authorization:'Bearer '+token}});assert.equal(r.status,200);const bytes=Buffer.from(await r.arrayBuffer());assert.ok(bytes.length>5000);await writeFile(path.join(out,name),bytes);}
async function captureUI(name){await until(()=>evaluate(`!!document.querySelector('.connection .online')`));await evaluate(`document.querySelector('[aria-label="订阅用量配置引导"]')?.scrollIntoView({block:'center'})`);await writeFile(path.join(out,name),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));}
async function archive(name){const r=await fetch(base+'/api/v1/export',{headers:{authorization:'Bearer '+token}});assert.equal(r.status,200);const file=path.join(root,name);await writeFile(file,Buffer.from(await r.arrayBuffer()));return file;}

function toLua(value) {
 if(value===null)return 'nil';if(typeof value==='string')return JSON.stringify(value);if(typeof value!=='object')return String(value);
 return '{'+(Array.isArray(value)?value.map(toLua):Object.entries(value).map(([k,v])=>'['+JSON.stringify(k)+']='+toLua(v))).join(',')+'}';
}
async function property(label,value){
 await evaluate(`(()=>{const e=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()===${JSON.stringify(label)});const i=e.querySelector('select,input');if(i.type==='checkbox')i.checked=${JSON.stringify(value)};else i.value=${JSON.stringify(String(value))};i.dispatchEvent(new Event('change',{bubbles:true}));})()`);
 await valid();
}
async function editSource(replace){const p=await api('project');await api('project','PUT',{revision:p.revision,source:replace(p.source),scripts:p.scripts});return valid();}
async function exportInspect(name){
 const file=await archive(name);
 const code=`import sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); data=b'\\n'.join(z.read(n) for n in z.namelist()); assert not any(s in data for s in [b'accountId',b'FICTIONAL-ACCOUNT',b'claude@',b'fictional@example.invalid',b'auth.json',b'Bearer ']); assert b'usage.subscription' in data`;
 const r=spawnSync('/usr/bin/python3',['-c',code,file],{encoding:'utf8'});assert.equal(r.status,0,r.stderr);return file;
}
try {
 await start(true);let p=await api('project');const original=p.scene.components;
 check('opening_existing_project_has_library_without_instances_or_account_access',!!p.components['usage.subscription']&&!original.some(c=>c.component==='usage.subscription')&&p.data['usage.providers'].length===0&&p.applied_revision===null);
 check('existing_project_and_pet_script_bytes_preserved',originalProject.equals(await readFile(path.join(project,'project.toml')))&&originalPet.equals(await readFile(path.join(project,'components/pet.lua'))));
 check('builtin_usage_does_not_enter_project_scripts',!Object.values(p.scripts).some(s=>s.includes('id="usage.subscription"')));
 check('no_auto_save_or_apply',!existsSync(path.join(data,'project.zip'))&&!existsSync(path.join(data,'applied.zip')));
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1800,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','pipe','pipe']});
 chrome.stderr.on('data',b=>chromeLog+=b);chrome.stdout.on('data',b=>chromeStdout+=b);chrome.on('error',e=>{chromeSpawnError={code:e.code||null,message:e.message};});
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null||chromeSpawnError)throw new Error(JSON.stringify({stage:'chrome_startup',exit_code:chrome.exitCode,signal:chrome.signalCode,spawn_error:chromeSpawnError,stderr:chromeLog}));return existsSync(path.join(root,'chrome/DevToolsActivePort'));});
 const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];
 const tabs=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();
 ws=new WebSocket(tabs.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));let id=0;const pending=new Map();
 ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const q=pending.get(m.id);pending.delete(m.id);m.error?q.reject(new Error(m.error.message)):q.resolve(m.result);}else if(m.method==='Page.loadEventFired')pageLoaded=true;else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);else if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')consoleErrors.push(m.params.args.map(a=>a.value||a.description).join(' '));});
 send=(method,params={})=>new Promise((resolve,reject)=>{const n=++id;pending.set(n,{resolve,reject});ws.send(JSON.stringify({id:n,method,params}));});
 evaluate=async expression=>{const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;};
 await send('Runtime.enable');await send('Page.enable');await navigate();
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(b=>b.textContent.includes('usage.subscription')).click()`);
 await until(async()=>(await api('project')).scene.components.some(c=>c.component==='usage.subscription'));p=await valid();
 check('chrome_manual_library_add_keeps_existing_instances',p.scene.components.length===original.length+1&&JSON.stringify(p.scene.components.slice(0,-1))===JSON.stringify(original));
 check('manual_add_has_default_binding_and_safe_properties',p.scene.components.at(-1).bindings.providers==='@default'&&p.scene.components.at(-1).props.refresh_seconds===300&&Object.values(p.components['usage.subscription'].properties).every(p=>p.type!=='string'));
 check('manual_add_preserves_colliding_custom_script',p.scripts['subscription_usage.lua']===existingLua&&p.components['usage.subscription'].file!=='subscription_usage.lua');
 check('manual_add_copies_editable_lua_only_after_user_action',!!p.scripts[p.components['usage.subscription'].file]&&p.scripts[p.components['usage.subscription'].file].includes('id="usage.subscription"'));
 check('draft_does_not_collect_or_apply',p.data['usage.providers'].length===0&&p.applied_revision===null);
 check('chrome_native_guide_and_no_credential_fields',await evaluate(`(()=>{const e=document.querySelector('[aria-label="订阅用量配置引导"]');return e.textContent.includes('ChatGPT 登录')&&e.textContent.includes('不发送模型请求')&&!e.querySelector('input');})()`));
 await captureUI('ui-native-guide.png');
 await property('数据源','OpenUsage');await property('额度提供方','claude');await property('刷新间隔（秒）',120);await property('显示比例','已用');
 await until(async()=>{const c=(await api('project')).scene.components.at(-1);return c.props.source==='OpenUsage'&&c.props.provider==='claude'&&c.props.refresh_seconds===120&&c.props.display==='已用';});
 check('chrome_settings_persist_without_account_selector',(await api('project')).scene.components.at(-1).props.source==='OpenUsage');
 check('chrome_openusage_configuration_guide',await evaluate(`document.querySelector('[aria-label="订阅用量配置引导"]').textContent.includes('openusage.limits.v2')&&document.querySelector('[aria-label="订阅用量配置引导"]').textContent.includes('未实现其原生适配')`));
 await captureUI('ui-openusage-guide.png');
 // The official helper is absent on this machine. Assert that before enabling an
 // applied component, so this acceptance can never reach an installed real account CLI.
 assert.ok(!existsSync('/usr/local/bin/openusage'),'Refusing real OpenUsage account access in acceptance');
 await api('template','POST',{revision:(await api('project')).revision,blank:true});await valid();await navigate();
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(b=>b.textContent.includes('usage.subscription')).click()`);await until(async()=>(await api('project')).scene.components.length===1);await valid();
 await property('数据源','OpenUsage');await until(async()=>(await api('project')).scene.components[0].props.source==='OpenUsage');await saveApply();
 await until(async()=>(await api('project')).data['usage.providers'][0]?.status==='unavailable');p=await api('project');
 check('applied_missing_openusage_has_real_configuration_state',p.data['usage.providers'][0].message.includes('未安装')&&p.data['usage.providers'][0].windows.length===0&&p.data['usage.providers'][0].fetched_at===null);
 await snapshot('missing-openusage.png');
 // Disable before using a project-owned synthetic Lua fixture. This exercises the
 // actual scene renderer/UI with parser-produced sanitized data, without a production test hook.
 await property('启用采集',false);await until(async()=>(await api('project')).scene.components[0].props.enabled===false);await saveApply();await until(async()=>(await api('project')).data['usage.providers'].length===0);
 // CodexBar is configured only with collection disabled: this test must never
 // invoke an installed real CLI or touch an account, even when one is available.
 await property('数据源','CodexBar');await property('额度提供方','claude');await saveApply();
 check('codexbar_guide_and_no_credential_inputs',await evaluate(`(()=>{const e=document.querySelector('[aria-label="订阅用量配置引导"]');return e.textContent.includes('Install CLI')&&e.textContent.includes('可能刷新')&&!e.querySelector('input');})()`));
 await captureUI('ui-codexbar-guide.png');await navigate();
 await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);await until(()=>evaluate(`!!document.querySelector('.layer-row')`));await evaluate(`document.querySelector('.layer-row').click()`);await valid();
 p=await api('project');check('codexbar_save_apply_refresh_keeps_source_without_collection',p.scene.components[0].props.source==='CodexBar'&&p.scene.components[0].props.provider==='claude'&&p.scene.components[0].props.enabled===false&&p.data['usage.providers'].length===0);
 const fixtureDir=process.env.TROFEO_USAGE_FIXTURES||'artifacts/subscription-usage/pixels';
 const sanitized=JSON.parse(await readFile(path.join(fixtureDir,'synthetic-providers.json'),'utf8'));
 const stock=await readFile('studio-templates/zen/components/subscription_usage.lua','utf8');
 p=await api('project');const scripts={...p.scripts,[p.components['usage.subscription'].file.startsWith(':')?'synthetic_usage.lua':p.components['usage.subscription'].file]:'-- SYNTHETIC ACCEPTANCE FIXTURE; percentages and plans are fictional.\n'+stock.replace(' render=function(c)',' render=function(c)\n  c.props.enabled=true\n  c.data.providers='+toLua(sanitized))};
 await api('project','PUT',{revision:p.revision,source:p.source.replace('source = "OpenUsage"','source = "Codex 原生"').replace('source = "CodexBar"','source = "Codex 原生"'),scripts});await valid();await navigate();
 await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);
 await until(()=>evaluate(`Array.from(document.querySelectorAll('.layer-row')).some(e=>e.textContent.includes('订阅用量'))`));
 await evaluate(`Array.from(document.querySelectorAll('.layer-row')).find(e=>e.textContent.includes('订阅用量')).click()`);
 await until(()=>evaluate(`document.querySelector('.size-presets')!==null`));
 for(const variant of ['nano','mini','normal','large']){
  await evaluate(`Array.from(document.querySelectorAll('.size-presets button')).find(b=>b.textContent.trim()===${JSON.stringify(variant)}).click()`);await until(async()=>(await api('project')).scene.components[0].variant===variant);await valid();
  await snapshot('synthetic-'+variant+'.png');check('chrome_'+variant+'_valid_synthetic_preview',(await api('project')).diagnostics.length===0);
 }
 // Replace the native fixture with sanitized CodexBar parser output; keep the
 // persisted collector disabled while Lua supplies fictional preview-only data.
 const barFixture=JSON.parse(await readFile(path.join(fixtureDir,'synthetic-codexbar.json'),'utf8'));
 p=await api('project');const barScripts={...p.scripts,[p.components['usage.subscription'].file]:stock.replace(' render=function(c)',' render=function(c)\n  c.props.enabled=true\n  c.data.providers='+toLua(barFixture))};
 await api('project','PUT',{revision:p.revision,source:p.source.replace('source = "Codex 原生"','source = "CodexBar"').replace('source = "OpenUsage"','source = "CodexBar"'),scripts:barScripts});await valid();
 await navigate();await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);await until(()=>evaluate(`!!document.querySelector('.layer-row')`));await evaluate(`document.querySelector('.layer-row').click()`);await valid();
 for(const variant of ['nano','mini','normal','large']){
  await evaluate(`Array.from(document.querySelectorAll('.size-presets button')).find(b=>b.textContent.trim()===${JSON.stringify(variant)}).click()`);await until(async()=>(await api('project')).scene.components[0].variant===variant);await valid();
  await snapshot('codexbar-'+variant+'.png');check('chrome_codexbar_'+variant+'_sanitized_preview',(await api('project')).diagnostics.length===0&&(await api('project')).data['usage.providers'].length===0);
 }
 await property('显示比例','已用');await until(async()=>(await api('project')).scene.components[0].props.display==='已用');await snapshot('synthetic-used-large.png');await captureUI('ui-synthetic-large.png');
 await saveApply();await exportInspect('synthetic-snapshot.zip');p=await api('project');
 const serialized=JSON.stringify(p);for(const secret of ['FICTIONAL-ACCOUNT','accountId','claude@','fictional@example.invalid','auth.json'])assert.ok(!serialized.includes(secret),secret);
 check('api_project_and_export_have_no_account_identifiers_or_credentials',true);
 check('page_contains_no_account_identifiers',await evaluate(`!['FICTIONAL-ACCOUNT','accountId','claude@','fictional@example.invalid'].some(s=>document.body.textContent.includes(s))`));
 await stop();await start();p=await api('project');check('snapshot_restart_preserves_component_settings_and_safe_lua',p.scene.components[0].variant==='large'&&p.scene.components[0].props.enabled===false&&p.scene.components[0].props.display==='已用'&&p.diagnostics.length===0&&p.data['usage.providers'].length===0);
 check('usb_audio_never_requested',!p.output.requested&&!p.audio_enabled);
 check('zero_browser_exceptions_and_console_errors',errors.length===0&&consoleErrors.length===0);
 await writeFile(path.join(out,'integration.json'),JSON.stringify({passed:checks.length,checks,browser_errors:errors,console_errors:consoleErrors,usb_disabled:true,temporary_cwd_data_agents_profile:true,synthetic_lua_fixture:true,raw_account_response_saved:false,cleanup:true},null,2));
 console.log(JSON.stringify({passed:checks.length,checks}));
} finally {
 const devtools=path.join(root,'chrome/DevToolsActivePort');
 await writeFile(path.join(out,'chrome-startup.json'),JSON.stringify({binary:process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',pid:chrome?.pid??null,profile:path.join(root,'chrome'),remote_debugging_port_requested:0,devtools_ready:existsSync(devtools),exit_code_before_cleanup:chrome?.exitCode??null,signal_before_cleanup:chrome?.signalCode??null,spawn_error:chromeSpawnError,stderr:chromeLog.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]'),stdout:chromeStdout.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]')},null,2)+'\n');

 if(ws)ws.close();if(chrome&&chrome.exitCode===null&&chrome.signalCode===null){const done=new Promise(r=>chrome.once('exit',r));chrome.kill('SIGTERM');await done;}
 await stop();await writeFile(path.join(out,'isolated-engine.log'),engineLog.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]'));await rm(root,{recursive:true,force:true});
}
