// Isolated native Rust preview/API + Chrome. Never discovers or opens a real instance.
import {spawn} from 'node:child_process';
import {mkdtemp,mkdir,readFile,writeFile,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const binary=path.resolve(process.argv[2]||'target/release/trofeo-studio');
const root=await mkdtemp(path.join(tmpdir(),'trofeo-standalone-')),data=path.join(root,'data'),project=path.join(root,'project'),out=path.resolve(process.env.TROFEO_TEST_OUTPUT||'artifacts/standalone-pet');
await mkdir(path.join(project,'components'),{recursive:true});await mkdir(out,{recursive:true});
// Reconstruct the exact early stock still present in real projects without
// reading any live project. Runtime upgrade must supply the new default only.
const stock=(await readFile('studio-templates/zen/legacy/pet-v015.lua','utf8'))
 .replace('-- DSH artwork: CC BY-NC-SA 4.0; bundled default or project-owned import.','-- DSH artwork is imported by the user; no third-party animation is bundled here.')
 .replace('label="宠物素材",default="dsh"','label="宠物素材",default=""');
await writeFile(path.join(project,'components/pet.lua'),stock);
await writeFile(path.join(project,'project.toml'),'schema_version = 1\nname = "独立宠物隔离验收"\n[canvas]\nwidth = 1920\nheight = 462\nbackground = "#101018"\n[canvas.grid]\nmode = "logical"\nenabled = true\ncolumns = 24\nrows = 6\n[render]\nactive_fps = 12\nidle_fps = 2\njpeg_quality = 88\n');
const env={...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agents')};for(const p of ['KIMI','CODEX','CLAUDE','CURSOR','DSH'])delete env['TROFEO_'+p+'_SESSIONS'];
let chromeSpawnError=null,chromeStdout='';
let engine,chrome,ws,base,token,info,send,evaluate,chromeLog='',engineLog='',loaded=false;
const checks=[],errors=[],consoleErrors=[];
const delay=ms=>new Promise(r=>setTimeout(r,ms));
function check(name,value){assert.ok(value,name);checks.push(name);console.log('PASS',name);}
async function until(f){for(let i=0;i<500;i++){if(await f())return;await delay(50);}throw new Error('Standalone acceptance timed out');}
async function api(route,method='GET',body){const r=await fetch(base+'/api/v1/'+route,{method,headers:{authorization:'Bearer '+token,...(body?{'content-type':'application/json'}:{})},body:body===undefined?undefined:JSON.stringify(body)});const text=await r.text();assert.equal(r.status,200,route+': '+text.slice(0,200));return text?JSON.parse(text):null;}
async function valid(){await until(async()=>{const p=await api('project');assert.equal(p.output.requested,false);return p.valid_revision===p.revision;});return api('project');}
async function start(initial=false){engine=spawn(binary,['serve','--data-dir',data,'--mode','webserver','--no-usb',...(initial?['--project',project]:[])],{env,cwd:root,stdio:['ignore','ignore','pipe']});engine.stderr.on('data',b=>engineLog+=b);await until(async()=>{if(engine.exitCode!==null)throw new Error(engineLog);const f=path.join(data,'instance.json');if(!existsSync(f))return false;const text=await readFile(f,'utf8');if(!text)return false;info=JSON.parse(text);return info.pid===engine.pid;});const u=new URL(info.url);base=u.origin;token=new URLSearchParams(u.hash.slice(1)).get('token');await valid();}
async function stop(){if(engine&&engine.exitCode===null&&engine.signalCode===null){const done=new Promise(r=>engine.once('exit',r));engine.kill('SIGINT');await done;}}
async function hook(provider,event,id=provider){const child=spawn(binary,['agent-hook','--provider',provider,'--data-dir',data],{env,cwd:root,stdio:['pipe','ignore','pipe']});let log='';child.stderr.on('data',b=>log+=b);child.stdin.end(JSON.stringify({session_id:id,hook_event_name:event,tool_name:'Bash',tool_use_id:'t',requires_user_input:event==='PermissionRequest'}));assert.equal(await new Promise(r=>child.once('exit',r)),0,log);}
async function any(state,provider){await until(async()=>{const p=await api('project');return p.data['agents.any.state']===state&&(!provider||p.data['agents.any.provider']===provider);});}
async function navigate(){const url=new URL(info.url);url.searchParams.set('acceptance',String(Date.now()));loaded=false;await send('Page.navigate',{url:url.href});await until(()=>loaded);await until(()=>evaluate(`Array.from(document.querySelectorAll('.component-tile')).some(b=>b.textContent.includes('pet.dsh'))`));}
async function property(label,value){await evaluate(`(()=>{const row=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()===${JSON.stringify(label)});const el=row.querySelector('input,select');if(el.type==='checkbox')el.checked=${JSON.stringify(value)};else el.value=${JSON.stringify(String(value))};el.dispatchEvent(new Event('change',{bubbles:true}));})()`);await delay(150);return valid();}
async function saveApply(){const p=await valid();await api('save','POST');await api('apply','POST',{revision:p.revision});await until(async()=>(await api('project')).applied_revision===p.revision);return valid();}
async function snapshot(name){const r=await fetch(base+'/api/v1/snapshot',{headers:{authorization:'Bearer '+token}});assert.equal(r.status,200);const bytes=Buffer.from(await r.arrayBuffer());await writeFile(path.join(out,name),bytes);return bytes;}
async function capture(name){await writeFile(path.join(out,name),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));}
try {
 await start(true);let p=await api('project');
 check('no_automatic_pet_save_apply_or_asset_copy',p.scene.components.length===0&&p.applied_revision===null&&p.assets.length===0&&!existsSync(path.join(data,'project.zip')));
 check('any_catalog_real_defaults',p.components['pet.dsh'].properties.provider.default==='any'&&p.components['pet.dsh'].inputs.state.default_binding==='agents.any.state'&&p.components['pet.dsh'].properties.framing.default==='自动主体裁剪');
 check('early_stock_upgrades_idle_default_without_rewriting_lua',p.components['pet.dsh'].properties.idle_interval.default===5&&p.scripts['pet.lua']===stock&&(await readFile(path.join(project,'components/pet.lua'),'utf8'))===stock);
 // This offline/hook suite deliberately has no --demo: synthetic Agent states
 // would contradict the unavailable-adapter assertions. The 12fps smoke uses demo.
 // With an empty Agent home and no hooks all five adapters are unavailable.
 await until(async()=>['offline','unknown'].includes((await api('project')).data['agents.any.state']));
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1800,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','pipe','pipe']});chrome.stderr.on('data',b=>chromeLog+=b);chrome.stdout.on('data',b=>chromeStdout+=b);chrome.on('error',e=>{chromeSpawnError={code:e.code||null,message:e.message};});
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null||chromeSpawnError)throw new Error(JSON.stringify({stage:'chrome_startup',exit_code:chrome.exitCode,signal:chrome.signalCode,spawn_error:chromeSpawnError,stderr:chromeLog}));return existsSync(path.join(root,'chrome/DevToolsActivePort'));});const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];const targets=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();ws=new WebSocket(targets.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));let n=0;const pending=new Map();
 ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const q=pending.get(m.id);pending.delete(m.id);m.error?q.reject(new Error(m.error.message)):q.resolve(m.result);}else if(m.method==='Page.loadEventFired')loaded=true;else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);else if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')consoleErrors.push(m.params.args.map(a=>a.value||a.description).join(' '));});
 send=(method,params={})=>new Promise((resolve,reject)=>{const id=++n;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));});evaluate=async expression=>{const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;};await send('Runtime.enable');await send('Page.enable');await navigate();
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(b=>b.textContent.includes('pet.dsh')).click()`);await until(async()=>(await api('project')).scene.components.length===1);p=await valid();
 check('chrome_new_instance_actual_any_binding',p.scene.components[0].props.provider==='any'&&p.scene.components[0].bindings.state==='@default'&&p.scene.components[0].bindings.needs_attention==='@default'&&p.scene.components[0].props.react_to_agents===true&&p.scene.components[0].props.idle_interval===5);
 check('chrome_clear_standalone_controls',await evaluate(`document.querySelector('[aria-label="独立宠物说明"]').textContent.includes('不绑定')&&Array.from(document.querySelectorAll('option')).some(o=>o.value==='any'&&o.textContent.includes('任意 Agent'))`));
 check('pet_presets_minimum_metadata_and_ui_have_no_nano',Object.keys(p.components['pet.dsh'].sizes).sort().join(',')==='large,mini,normal'&&p.components['pet.dsh'].minimum_size.width===160&&p.components['pet.dsh'].minimum_size.height===80&&await evaluate(`Array.from(document.querySelectorAll('.size-presets button')).map(b=>b.textContent.trim()).join(',')==='mini,normal,large'&&document.querySelector('[aria-label="宠物最小尺寸"]').textContent.includes('旧 nano')`));
 const rejected=structuredClone(p.scene);rejected.canvas.grid.mode='pixel';rejected.canvas.grid.enabled=false;delete rejected.components[0].cell;Object.assign(rejected.components[0],{width:80,height:40,variant:'nano'});
 const bad=await fetch(base+'/api/v1/layout',{method:'PUT',headers:{authorization:'Bearer '+token,'content-type':'application/json'},body:JSON.stringify({revision:p.revision,scene:rejected})});assert.equal(bad.status,422);assert.ok((await bad.json()).error.includes('160×80'));
 check('pet_small_layout_api_rejected_without_revision_or_component_changes',(await api('project')).revision===p.revision&&JSON.stringify((await api('project')).scene.components)===JSON.stringify(p.scene.components));
 await evaluate(`(()=>{const e=Array.from(document.querySelectorAll('.geometry-grid label')).find(e=>e.querySelector('span')?.textContent.trim()==='W').querySelector('input');e.value='1';e.dispatchEvent(new Event('change',{bubbles:true}));})()`);await delay(250);
 check('pet_small_geometry_ui_rejected_without_revision_change',(await api('project')).revision===p.revision&&await evaluate(`Number(Array.from(document.querySelectorAll('.geometry-grid label')).find(e=>e.querySelector('span')?.textContent.trim()==='W').querySelector('input').min)>=2`));
 // Set actual 4x4 cells through layout, then let Chrome show the same Rust preview.
 let scene=p.scene;scene.components[0].cell={col:0,row:0,columns:4,rows:4};scene.components[0].props.show_status=false;scene.components[0].show_border=false;await api('layout','PUT',{revision:p.revision,scene});await valid();await delay(800);
 const first=await snapshot('no-agent-crop-a.png');await delay(1200);const second=await snapshot('no-agent-crop-b.png');check('no_agent_independent_animation_advances',!first.equals(second));
 await hook('dsh','PermissionRequest');await any('waiting_approval','dsh');await hook('codex','PreToolUse');await any('running','codex');check('any_running_outranks_waiting',true);
 await hook('kimi','Stop');await any('running','codex');check('new_completion_cannot_cover_running_agent',true);
 await hook('cursor','StopFailure');await any('running','codex');check('new_error_cannot_cover_running_agent',true);
 await hook('codex','Stop');await any('waiting_approval','dsh');check('waiting_selected_after_activity_finishes',true);
 await hook('dsh','Stop');await until(async()=>['completed','error'].includes((await api('project')).data['agents.any.state']));check('terminal_selected_only_without_activity_or_wait',true);
 await hook('codex','PreToolUse','parallel-busy');await hook('codex','PermissionRequest','parallel-wait');await any('running','codex');check('same_provider_multiple_sessions_activity_first',true);
 // Default property UI is refreshed after an API layout edit.
 await navigate();await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);await evaluate(`document.querySelector('.layer-row').click()`);await until(()=>evaluate(`!!document.querySelector('[aria-label="独立宠物说明"]')`));
 check('chrome_idle_interval_label_default_and_bounds',await evaluate(`(()=>{const row=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='待机间隔');const i=row?.querySelector('input');return i?.type==='number'&&i.value==='5'&&i.min==='0'&&i.max==='60';})()`));
 p=await property('待机间隔',0);check('chrome_zero_interval_keeps_immediate_mode',p.scene.components[0].props.idle_interval===0);
 p=await property('待机间隔',60);check('chrome_maximum_idle_interval',p.scene.components[0].props.idle_interval===60);
 p=await property('待机间隔',5);check('chrome_restores_default_interval',p.scene.components[0].props.idle_interval===5&&p.scripts['pet.lua']===stock);
 p=await property('画面范围','完整画面');check('framing_ui_updates_persistent_property',p.scene.components[0].props.framing==='完整画面');await delay(600);await snapshot('4x4-full.png');
 p=await property('主体缩放（65%–100%）',0.8);check('scale_ui_updates_persistent_property',p.scene.components[0].props.scale===0.8);
 p=await property('响应 Agent（关闭后独立运行）',false);check('agent_reactions_can_be_disabled',p.scene.components[0].props.react_to_agents===false&&p.data['agents.any.state']==='running');
 check('fit_control_chinese_labels_and_stable_values',await evaluate(`(()=>{const row=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='图片适配');return !!row&&Array.from(row.querySelectorAll('option')).some(o=>o.value==='cover'&&o.textContent.includes('填满裁切'))&&row.querySelector('select').value==='contain';})()`));
 for(const framing of ['自动主体裁剪','完整画面']){
  await property('画面范围',framing);await property('图片适配','contain');await delay(400);const contain=await snapshot('fit-'+(framing==='完整画面'?'full':'crop')+'-contain.png');
  p=await property('图片适配','cover');await delay(400);const cover=await snapshot('fit-'+(framing==='完整画面'?'full':'crop')+'-cover.png');
  check('fit_'+framing+'_persistent_and_preview_different',p.scene.components[0].props.fit==='cover'&&!cover.equals(contain)&&p.diagnostics.length===0);
 }
 await saveApply();await navigate();await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);await until(()=>evaluate(`!!document.querySelector('.layer-row')`));await evaluate(`document.querySelector('.layer-row').click()`);await valid();
 check('fit_save_apply_refresh_keeps_cover',(await api('project')).scene.components[0].props.fit==='cover'&&await evaluate(`Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='图片适配').querySelector('select').value==='cover'`));
 await capture('ui-cover-fit.png');await property('图片适配','contain');
 await property('画面范围','自动主体裁剪');await property('主体缩放（65%–100%）',1);await delay(600);await snapshot('4x4-auto-crop.png');await capture('ui-independent-crop.png');
 p=await property('Agent','kimi');await evaluate(`Array.from(document.querySelectorAll('.inspector button')).find(b=>b.textContent.trim()==='数据绑定').click()`);await until(()=>evaluate(`document.querySelector('.inspector').textContent.includes('默认 · agents.kimi.state')`));check('provider_binding_label_matches_runtime_source',true);
 // Explicit manual state binding remains authoritative across property changes.
 p=await valid();scene=p.scene;scene.components[0].bindings.state='agents.claude.state';scene.components[0].bindings.needs_attention='';await api('layout','PUT',{revision:p.revision,scene});await valid();
 await navigate();await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);await evaluate(`document.querySelector('.layer-row').click()`);await until(()=>evaluate(`!!document.querySelector('[aria-label="独立宠物说明"]')`));await property('Agent','cursor');p=await valid();check('manual_binding_survives_provider_change',p.scene.components[0].bindings.state==='agents.claude.state'&&p.scene.components[0].bindings.needs_attention==='');
 await property('主体缩放（65%–100%）',0.85);p=await saveApply();const saved=JSON.stringify(p.scene.components[0]);const applied=await readFile(path.join(data,'applied.zip'));check('explicit_crop_scale_disabled_and_manual_settings_saved',p.scene.components[0].props.scale===0.85&&p.scene.components[0].props.framing==='自动主体裁剪'&&!p.scene.components[0].props.react_to_agents&&p.scene.components[0].props.idle_interval===5&&p.scripts['pet.lua']===stock);
 await stop();await start();p=await api('project');check('save_apply_restart_retains_all_explicit_settings',JSON.stringify(p.scene.components[0])===saved&&p.applied_revision!==null&&applied.equals(await readFile(path.join(data,'applied.zip')))&&p.diagnostics.length===0);
 await navigate();await delay(600);await snapshot('restarted-crop.png');check('restart_keeps_assets_embedded_and_usb_disabled',p.assets.length===0&&!p.output.requested);
 check('zero_browser_exceptions_and_console_errors',errors.length===0&&consoleErrors.length===0);
 await writeFile(path.join(out,'integration.json'),JSON.stringify({passed:checks.length,checks,browser_errors:errors,console_errors:consoleErrors,usb_disabled:true,isolated_agent_home:true,temporary_data:true,cleanup:true},null,2));
} finally {
 const devtools=path.join(root,'chrome/DevToolsActivePort');
 await writeFile(path.join(out,'chrome-startup.json'),JSON.stringify({binary:process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',pid:chrome?.pid??null,profile:path.join(root,'chrome'),remote_debugging_port_requested:0,devtools_ready:existsSync(devtools),exit_code_before_cleanup:chrome?.exitCode??null,signal_before_cleanup:chrome?.signalCode??null,spawn_error:chromeSpawnError,stderr:chromeLog.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]'),stdout:chromeStdout.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]')},null,2)+'\n');

 if(ws)ws.close();if(chrome&&chrome.exitCode===null&&chrome.signalCode===null){const done=new Promise(r=>chrome.once('exit',r));chrome.kill('SIGTERM');await done;}await stop();await writeFile(path.join(out,'isolated-engine.log'),engineLog.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]'));await rm(root,{recursive:true,force:true});
}
