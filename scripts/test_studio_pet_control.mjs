// Original state fixtures only. Own engine, temporary cwd/data/Agent home/Chrome profile; USB disabled.
import {spawn} from 'node:child_process';
import {mkdtemp,mkdir,readFile,writeFile,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const binary=path.resolve(process.argv[2]||'target/release/trofeo-studio');
const root=await mkdtemp(path.join(tmpdir(),'trofeo-pet-control-')),data=path.join(root,'data'),project=path.join(root,'project'),out=path.resolve(process.env.TROFEO_TEST_OUTPUT||'artifacts/pet-control');
await mkdir(path.join(project,'components'),{recursive:true});await mkdir(out,{recursive:true});
for(const file of ['pet','agent','external_text'])await writeFile(path.join(project,'components',file+'.lua'),await readFile('studio-templates/zen/components/'+file+'.lua'));
await writeFile(path.join(project,'project.toml'),`schema_version = 1
name = "独占控制隔离验收"
[canvas]
width = 1920
height = 462
background = "#101018"
[canvas.grid]
mode = "pixel"
enabled = false
[[components]]
id = "pet"
component = "pet.dsh"
x = 8
y = 8
width = 320
height = 308
[components.props]
provider = "codex"
react_to_agents = false
[components.bindings]
state = "agents.kimi.state"
needs_attention = "agents.kimi.needs_attention"
[[components]]
id = "agent"
component = "agent.card"
x = 360
y = 8
width = 400
height = 308
[components.props]
provider = "Codex"
[components.bindings]
agents = "@default"
status = "agents.kimi.status"
[[components]]
id = "other"
component = "external.text"
x = 800
y = 8
width = 400
height = 160
[components.bindings]
value = "external.other.message"
`);
const env={...process.env,TROFEO_AGENT_HOME:path.join(root,'agents')};for(const p of ['DSH','KIMI','CODEX','CLAUDE','CURSOR'])delete env['TROFEO_'+p+'_SESSIONS'];
let engine,chrome,ws,base,management,info,send,evaluate,engineLog='',chromeLog='';
const checks=[],errors=[],consoleErrors=[],delay=ms=>new Promise(r=>setTimeout(r,ms));
const check=(name,ok)=>{assert.ok(ok,name);checks.push(name);console.log('PASS',name);};
async function until(fn){for(let i=0;i<400;i++){if(await fn())return;await delay(50);}throw new Error('Pet control acceptance timed out');}
async function req(route,method='GET',body,expected=200,token=management,extra={}){
 const response=await fetch(base+'/api/v1/'+route,{method,headers:{...(token?{Authorization:'Bearer '+token}:{}),...(body!==undefined?{'Content-Type':'application/json'}:{}),...extra},body:body===undefined?undefined:JSON.stringify(body)});
 const text=await response.text();assert.equal(response.status,expected,route+': '+text.slice(0,200));return response.headers.get('content-type')?.includes('json')?JSON.parse(text):text;
}
async function start(initial=false){
 engine=spawn(binary,['serve','--data-dir',data,'--mode','webserver','--no-usb',...(initial?['--project',project]:[])],{env,cwd:root,stdio:['ignore','ignore','pipe']});engine.stderr.on('data',b=>engineLog+=b);
 await until(async()=>{if(engine.exitCode!==null)throw new Error(engineLog);if(!existsSync(path.join(data,'instance.json')))return false;const text=await readFile(path.join(data,'instance.json'),'utf8');if(!text)return false;info=JSON.parse(text);return info.pid===engine.pid;});
 const url=new URL(info.url);base=url.origin;management=new URLSearchParams(url.hash.slice(1)).get('token');await until(async()=>{const p=await req('project');assert.equal(p.output.requested,false);return p.valid_revision===p.revision;});
}
async function stop(){if(engine&&engine.exitCode===null&&engine.signalCode===null){const done=new Promise(r=>engine.once('exit',r));engine.kill('SIGINT');await done;}}
async function hook(provider,event,id=provider){const child=spawn(binary,['agent-hook','--provider',provider,'--data-dir',data],{env,cwd:root,stdio:['pipe','ignore','ignore']});child.stdin.end(JSON.stringify({session_id:id,hook_event_name:event,tool_name:'Bash',tool_use_id:id,requires_user_input:true}));assert.equal(await new Promise(r=>child.once('exit',r)),0);}
async function resolved(state,status='ok'){await until(async()=>{const p=await req('project');const c=p.data['studio.pet_control'];assert.equal(p.output.requested,false);return c?.enabled&&c.state===state&&c.status===status;});}
async function navigate(){const u=new URL(info.url);u.searchParams.set('check',String(Date.now()));await send('Page.navigate',{url:u.href});await until(()=>evaluate(`document.querySelector('.component-tile')!==null`));}
async function click(text){await evaluate(`(()=>{const b=Array.from(document.querySelectorAll('button')).find(b=>b.textContent.trim()===${JSON.stringify(text)});if(!b||b.disabled)throw new Error('Button unavailable');b.click();})()`);}
async function input(label,value){await evaluate(`(()=>{const e=document.querySelector('[aria-label="'+${JSON.stringify(label)}+'"]');if(e.type==='checkbox')e.checked=${JSON.stringify(value)};else e.value=${JSON.stringify(value)};e.dispatchEvent(new Event(e.tagName==='SELECT'||e.type==='checkbox'?'change':'input',{bubbles:true}));})()`);}
async function selectLayer(id){await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);await evaluate(`Array.from(document.querySelectorAll('.layer-row')).find(e=>e.textContent.includes(${JSON.stringify(id)})).click()`);}
const fields={state:{type:'string'},attention:{type:'boolean'},number:{type:'number'}};
const batch=(state,ttl_ms=30000)=>({values:{state:{type:'string',value:state,ttl_ms},attention:{type:'boolean',value:false,ttl_ms:30000}}});
try {
 await start(true);let p=await req('project');check('default_disabled',p.pet_control.enabled===false);
 await req('save','POST');await req('apply','POST',{revision:p.revision});await until(async()=>(await req('project')).applied_revision===p.revision);
 p=await req('project');const invariant=JSON.stringify([p.revision,p.saved_revision,p.applied_revision,p.source,p.scene,p.scenes,p.display,p.output,p.audio_enabled]);
 const snapshots=await Promise.all(['project.zip','draft.zip','applied.zip'].map(f=>readFile(path.join(data,f))));
 const token=(await req('external/apps','POST',{action:'create',app_id:'dsh',name:'模拟DSH',fields})).token;
 const other=(await req('external/apps','POST',{action:'create',app_id:'other',fields:{state:{type:'string'},message:{type:'string'}}})).token;
 const config={enabled:true,app_id:'dsh',state_field:'state',attention_field:'attention'};
 for(const [method,body] of [['GET',undefined],['PUT',config]]){await req('external/pet-control',method,body,401,null);await req('external/pet-control',method,body,403,token);}
 await req('external/pet-control','PUT',config,403,management,{Origin:'https://invalid.example'});
 await req('external/pet-control','PUT',{...config,scene:{}},422);await req('external/pet-control','PUT',{...config,state_field:'number'},422);
 await req('external/pet-control','PUT',{...config,attention_field:'state'},422);await req('external/pet-control','PUT',{...config,app_id:'missing'},422);
 check('management_only_strict_typed_control',!(await req('external/pet-control')).enabled);
 await req('external/pet-control','PUT',config);await hook('codex','PreToolUse');await hook('kimi','PermissionRequest');await resolved('idle','unavailable');
 check('agent_activity_and_attention_cannot_occupy_empty_exclusive',true);
 await req('external/values','PUT',{values:{state:{type:'string',value:'error'},message:{type:'string',value:'其他组件仍正常'}}},200,other);await resolved('idle','unavailable');
 await until(async()=>(await req('project')).data['external.other.message']==='其他组件仍正常');check('other_application_cannot_control_pet',(await req('external/pet-control')).state==='idle');
 await req('external/values','PUT',{...batch('running'),enabled:false},422,token);
 await req('external/values','PUT',{values:{'external.dsh.state':{type:'string',value:'error'}}},403,other);
 for(const [route,method,body] of [['layout','PUT',{}],['project','PUT',{}],['save','POST'],['scenes','POST',{}],['external/apps','POST',{action:'revoke',app_id:'dsh'}]])await req(route,method,body,403,token);
 check('push_cannot_change_mode_scene_layout_bindings_or_other_components',true);
 await req('external/values','PUT',batch('thinking'),200,token);await resolved('thinking');
 await hook('claude','PermissionRequest');await hook('cursor','PreToolUse');await hook('codex','StopFailure');await resolved('thinking');check('third_party_state_survives_all_agent_events',true);
 await req('external/values','PUT',batch('running',1000),200,token);await resolved('running');await resolved('idle','stale');check('ttl_expiry_idle_without_agent_fallback',(await req('external/pet-control')).enabled);
 await req('external/values/state','DELETE',undefined,200,token);await resolved('idle','unavailable');check('deleted_state_idle',true);
 await req('external/values','PUT',batch('reviewing'),200,token);await resolved('reviewing');
 await stop();await start();await resolved('reviewing');check('restart_restores_exclusive_and_valid_ttl',true);
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1800,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','ignore','pipe']});chrome.stderr.on('data',b=>chromeLog+=b);
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null)throw new Error(chromeLog);return existsSync(path.join(root,'chrome/DevToolsActivePort'));});const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];const targets=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();ws=new WebSocket(targets.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));let n=0;const pending=new Map();
 ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const q=pending.get(m.id);pending.delete(m.id);m.error?q.reject(new Error(m.error.message)):q.resolve(m.result);}else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);else if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')consoleErrors.push(m.params.args.map(a=>a.value||a.description).join(' '));});
 send=(method,params={})=>new Promise((resolve,reject)=>{const id=++n;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));});evaluate=async expression=>{const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;};await send('Runtime.enable');await send('Page.enable');await navigate();
 await selectLayer('pet');await until(()=>evaluate(`document.querySelector('[aria-label="组件独占控制状态"]')!==null`));
 check('chrome_pet_provider_and_reaction_disabled',await evaluate(`(()=>{const rows=Array.from(document.querySelectorAll('.property-row'));return ['Agent','响应 Agent（关闭后独立运行）'].every(label=>rows.find(r=>r.querySelector('span')?.textContent.trim()===label)?.querySelector('select,input')?.disabled);})()`));
 await click('数据绑定');check('chrome_pet_default_and_custom_bindings_disabled',await evaluate(`Array.from(document.querySelectorAll('.inspector-content select')).every(e=>e.disabled)&&Array.from(document.querySelectorAll('.inspector-content button')).find(e=>e.textContent.trim()==='使用默认绑定').disabled`));
 await selectLayer('agent');check('chrome_agent_provider_disabled',await evaluate(`document.querySelector('[aria-label="监控 Agent"]').disabled`));
 await click('高级绑定');await click('展开高级绑定');check('chrome_agent_default_bindings_disabled',await evaluate(`Array.from(document.querySelectorAll('.inspector-content select')).every(e=>e.disabled)&&Array.from(document.querySelectorAll('.inspector-content button')).find(e=>e.textContent.trim()==='使用默认绑定').disabled`));
 await selectLayer('other');await click('数据绑定');check('chrome_unrelated_component_bindings_enabled',await evaluate(`Array.from(document.querySelectorAll('.inspector-content select')).some(e=>!e.disabled)`));
 await click('组件');await click('第三方数据');await until(()=>evaluate(`document.querySelector('[aria-label="独占控制当前状态"]')?.textContent.includes('external.dsh')`));
 check('chrome_management_entry_and_current_source',await evaluate(`document.querySelector('[aria-label="独占控制当前状态"]').textContent.includes('external.dsh')&&document.querySelector('[aria-label="第三方独占控制"]').checked`));
 await input('第三方独占控制',false);await click('保存独占控制设置');await until(async()=>!(await req('external/pet-control')).enabled);
 check('chrome_management_can_exit_exclusive',true);await click('×');
 await selectLayer('pet');await click('设计');await until(()=>evaluate(`!Array.from(document.querySelectorAll('.property-row')).find(r=>r.querySelector('span')?.textContent.trim()==='Agent')?.querySelector('select')?.disabled`));
 check('chrome_exit_restores_provider_reaction_and_manual_data',await evaluate(`(()=>{const rows=Array.from(document.querySelectorAll('.property-row'));return rows.find(r=>r.querySelector('span')?.textContent.trim()==='Agent').querySelector('select').value==='codex'&&!rows.find(r=>r.querySelector('span')?.textContent.trim()==='响应 Agent（关闭后独立运行）').querySelector('input').checked;})()`));
 await click('数据绑定');check('chrome_exit_restores_custom_binding',await evaluate(`Array.from(document.querySelectorAll('.property-row')).find(r=>r.querySelector('span')?.textContent.trim().startsWith('state ')).querySelector('select').value==='agents.kimi.state'`));
 await click('组件');await click('第三方数据');await until(()=>evaluate(`document.querySelector('[aria-label="独占控制当前状态"]')?.textContent.includes('external.dsh')`));await input('独占控制应用','dsh');await input('独占状态字段','state');await input('独占关注字段','attention');await input('第三方独占控制',true);await click('保存独占控制设置');await until(async()=>(await req('external/pet-control')).enabled);check('chrome_management_can_enable_selected_authorized_source',true);
 await req('external/apps','POST',{action:'update',app_id:'dsh',enabled:false});await resolved('idle','unavailable');await req('external/values','PUT',batch('running'),401,token);check('disabled_app_stays_exclusive_idle',true);
 await req('external/apps','POST',{action:'update',app_id:'dsh',enabled:true});await req('external/values','PUT',batch('running'),200,token);await resolved('running');
 await req('external/apps','POST',{action:'revoke',app_id:'dsh'});await resolved('idle','unavailable');await req('external/values','PUT',batch('running'),401,token);check('revoked_app_stays_exclusive_idle',true);
 await until(()=>evaluate(`document.querySelector('[aria-label="独占控制当前状态"]').textContent.includes('不可用')`));
 check('chrome_revoked_source_keeps_saved_selection',await evaluate(`(()=>{const e=document.querySelector('[aria-label="独占控制应用"]');return e.value==='dsh'&&e.selectedOptions[0].disabled&&e.selectedOptions[0].textContent.includes('已撤销');})()`));
 await writeFile(path.join(out,'ui-exclusive.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await click('×');await selectLayer('pet');await click('设计');await until(()=>evaluate(`document.querySelector('[aria-label="组件独占控制状态"]').textContent.includes('idle')`));await writeFile(path.join(out,'ui-disabled-bindings.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 p=await req('project');assert.equal(invariant,JSON.stringify([p.revision,p.saved_revision,p.applied_revision,p.source,p.scene,p.scenes,p.display,p.output,p.audio_enabled]));
 for(const [i,file] of ['project.zip','draft.zip','applied.zip'].entries())assert.ok(snapshots[i].equals(await readFile(path.join(data,file))),file+' unchanged');
 check('project_revision_snapshots_and_runtime_settings_unchanged',true);
 check('zero_browser_exceptions_console_errors_and_render_diagnostics',errors.length===0&&consoleErrors.length===0&&p.diagnostics.length===0);
 await writeFile(path.join(out,'integration.json'),JSON.stringify({passed:checks.length,checks,browser_errors:errors,console_errors:consoleErrors,usb_disabled:true,temporary_data_profile_cwd:true,cleanup:true},null,2));
} finally {
 if(ws)ws.close();if(chrome&&chrome.exitCode===null&&chrome.signalCode===null){const done=new Promise(r=>chrome.once('exit',r));chrome.kill('SIGTERM');await done;}await stop();await writeFile(path.join(out,'isolated-engine.log'),engineLog.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]'));await rm(root,{recursive:true,force:true});
}
