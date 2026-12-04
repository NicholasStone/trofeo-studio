// v0.14: original synthetic data, isolated engine/Chrome, no USB or real services.
import {spawn} from 'node:child_process';
import http from 'node:http';
import net from 'node:net';
import {mkdtemp,readFile,writeFile,mkdir,rm,chmod} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const binary=path.resolve(process.argv[2]||'target/release/trofeo-studio');
const root=await mkdtemp(path.join(tmpdir(),'trofeo-v014-')),data=path.join(root,'data'),out=path.resolve(process.env.TROFEO_TEST_OUTPUT||'artifacts/v0.14');await mkdir(out,{recursive:true});
let engine,chrome,ws,base,management,info;
let chromeDiagnostics="";
const checks=[],errors=[],pacing=[];
const project=path.join(root,'original-project');await mkdir(path.join(project,'components'),{recursive:true});
for(const mode of ['text','number','progress','badge'])await writeFile(path.join(project,'components',`external_${mode}.lua`),await readFile(`studio-templates/zen/components/external_${mode}.lua`));
await writeFile(path.join(project,'project.toml'),`schema_version = 1
name = "原创航站模拟"
[canvas]
width = 1920
height = 462
background = "#101018"
[canvas.grid]
mode = "pixel"
enabled = false
[render]
active_fps = 12
idle_fps = 2
jpeg_quality = 88
`+['number','progress','badge'].map((mode,i)=>`
[[components]]
id = "fixture-${mode}"
component = "external.${mode}"
x = ${(i+1)*475}
y = 10
width = 320
height = 160
[components.bindings]
value = "external.demo.${mode==='badge'?'ready':'progress'}"
`).join(''));

const delay=ms=>new Promise(r=>setTimeout(r,ms));
const check=(name,value)=>{assert.ok(value,name);checks.push(name);console.log('PASS',name);};
async function until(fn){for(let i=0;i<200;i++){if(await fn())return;await delay(100);}throw new Error('Acceptance wait timed out');}
async function req(route,method='GET',body,expected=200,token=management,extra={}){
 const r=await fetch(base+'/api/v1/'+route,{method,headers:{...(token?{Authorization:'Bearer '+token}:{}),...(body!==undefined?{'Content-Type':'application/json'}:{}),...extra},body:body===undefined?undefined:typeof body==='string'?body:JSON.stringify(body)});
 const text=await r.text();assert.equal(r.status,expected,`${route}: ${text.slice(0,200)}`);if(expected===429)assert.ok(r.headers.get('retry-after'));return r.headers.get('content-type')?.includes('json')?JSON.parse(text):text;
}
async function start(mode='webserver'){
 const env={...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agents')};for(const p of ['KIMI','CLAUDE','CODEX','CURSOR','DSH'])delete env['TROFEO_'+p+'_SESSIONS'];
 engine=spawn(binary,['serve','--project',project,'--data-dir',data,'--mode',mode,'--demo','--no-usb'],{stdio:'ignore',env});await until(()=>existsSync(path.join(data,'instance.json')));info=JSON.parse(await readFile(path.join(data,'instance.json'),'utf8'));if(mode==='simple'){assert.equal(info.address,null);return;}
 const u=new URL(info.url);base=u.origin;management=new URLSearchParams(u.hash.slice(1)).get('token');await until(async()=>(await req('project')).valid_revision!==null);
}
async function stop(){if(engine&&engine.exitCode===null&&engine.signalCode===null){const p=new Promise(r=>engine.once('exit',r));engine.kill('SIGINT');await p;}}
async function cli(args,input){const p=spawn(binary,['push','--data-dir',data,...args],{stdio:['pipe','pipe','pipe']});let stdout='',stderr='';p.stdout.on('data',b=>stdout+=b);p.stderr.on('data',b=>stderr+=b);p.stdin.end(input);const code=await new Promise(r=>p.once('exit',r));return {code,stdout,stderr};}
const batch=(value,ttl_ms=30000)=>({values:{message:{type:'string',value,ttl_ms}}});
try {
 await start();const initial=await req('project');const invariant=JSON.stringify([initial.revision,initial.saved_revision,initial.applied_revision,initial.source,initial.scene,initial.display,initial.output,initial.scenes]);
 const fields={message:{type:'string'},progress:{type:'number',unit:'%'},ready:{type:'boolean'},samples:{type:'array',element_type:'number'}};
 const a=await req('external/apps','POST',{action:'create',app_id:'demo',name:'原创航站',fields}),b=await req('external/apps','POST',{action:'create',app_id:'other',name:'隔离站',fields});let token=a.token;
 check('random_independent_credentials',token.length===64&&b.token!==token);
 await req('external/values','PUT',batch('x'),401,null);await req('external/status','GET',undefined,401,'a'.repeat(64));await req('external/values','PUT',batch('x'),401,management);
 check('external_requires_dedicated_credential',true);
 for(const [route,method,body] of [['project','GET'],['save','POST'],['apply','POST',{revision:1}],['scenes','POST',{}],['playback','POST',{}],['display','POST',{}],['runtime','POST',{mode:'simple'}],['import','POST',{}],['agents/hooks','POST',{}],['external/apps','GET'],['external/apps','POST',{action:'create',app_id:'review-denied',name:'模拟拒绝用例',fields:{}}]]){await req(route,method,body,403,token);}
 await req('session','POST',{token},401,token);check('third_party_cannot_manage_project_session_scenes_lua_display_or_hooks',!(await req('external/apps')).apps.some(a=>a.app_id==='review-denied'));
 await req('external/values','PUT',{values:{'external.other.message':{type:'string',value:'intrusion'}}},403,token);
 await req('external/values','PUT',{...batch('x'),display_name:'other'},422,token);check('namespace_and_identity_are_credential_owned',true);
 const receipt=await req('external/values','PUT',{values:{message:{type:'string',value:'模拟星港开放',ttl_ms:1000},progress:{type:'number',value:42},ready:{type:'boolean',value:false},samples:{type:'array',value:[3,-4,1.5]}}},200,token);
 check('batch_receipt_and_four_types',receipt.accepted_at>0&&receipt.update_id>0);
 let status=await req('external/status','GET',undefined,200,token);check('own_status_no_other_app',status.app_id==='demo'&&!JSON.stringify(status).includes('隔离站')&&status.fields.ready.value===false);
 await req('external/values','PUT',{values:{message:{type:'string',value:'must not commit'},progress:{type:'string',value:'wrong'}}},422,token);status=await req('external/status','GET',undefined,200,token);check('invalid_batch_is_atomic',status.fields.message.value==='模拟星港开放'&&status.update_id===receipt.update_id);
 await req('external/values','PUT',' '.repeat(65537),413,token);check('request_size_413',true);
 await until(async()=>(await req('external/apps')).apps.find(a=>a.app_id==='demo').fields.message.status==='stale');status=(await req('external/apps')).apps.find(a=>a.app_id==='demo');check('expiry_null_keeps_debug_last_value',status.fields.message.value===null&&status.fields.message.last_value==='模拟星港开放');
 await req('external/values/message','DELETE',undefined,200,token);check('delete_unavailable',(await req('external/apps')).apps.find(a=>a.app_id==='demo').fields.message.status==='unavailable');
 const hostStatus=await new Promise((resolve,reject)=>{const r=http.request(base+'/api/v1/external/status',{headers:{Host:'evil.invalid',Authorization:'Bearer '+token}},res=>{res.resume();resolve(res.statusCode);});r.on('error',reject);r.end();});assert.equal(hostStatus,403);await req('external/values','PUT',batch('x'),403,token,{Origin:'https://evil.invalid'});await req('external/values','PUT',batch('x'),403,token,{'Sec-Fetch-Site':'cross-site'});check('host_origin_cross_site_rejected',true);
 const current=await req('project');check('push_never_mutates_project_display_output_revision',invariant===JSON.stringify([current.revision,current.saved_revision,current.applied_revision,current.source,current.scene,current.display,current.output,current.scenes]));
 const sources=await req('sources');check('external_typed_sources_and_metadata',sources.some(s=>s.key==='external.demo.progress'&&s.type==='number'&&s.unit==='%')&&sources.some(s=>s.key==='external.demo.message.status'));
 const tokenFile=path.join(root,'demo-token');await writeFile(tokenFile,token,{mode:0o600});
 let c=await cli(['--app','demo','--token-file',tokenFile,'--binding','external.demo.message','--type','string','--value','在线模拟投递']);check('cli_online_single',c.code===0&&JSON.parse(c.stdout).update_id>receipt.update_id);
 c=await cli(['--app','demo','--token-file',tokenFile,'--stdin'],JSON.stringify(batch('在线批次')));check('cli_online_stdin',c.code===0);
 await chmod(tokenFile,0o644);c=await cli(['--app','demo','--token-file',tokenFile,'--stdin'],JSON.stringify(batch('denied')));check('cli_insecure_token_file_rejected',c.code!==0);await chmod(tokenFile,0o600);
 c=await cli(['--app','other','--token-file',tokenFile,'--stdin'],JSON.stringify(batch('denied')));check('cli_cross_app_rejected',c.code!==0);
 c=await cli(['--app','demo','--token-file',tokenFile,'--stdin'],'{broken');check('cli_corrupt_input_rejected',c.code!==0);
 for(const [program,args] of [['python3',[path.resolve('examples/external_push.py')]],['node',[path.resolve('examples/external_push.mjs')]],['sh',[path.resolve('examples/external_push.sh')]]]) {
  const example=spawn(program,args,{env:{...process.env,NO_PROXY:'127.0.0.1',no_proxy:'127.0.0.1',TROFEO_TOKEN_FILE:tokenFile,TROFEO_EXTERNAL_PORT:new URL(base).port},stdio:'ignore'});
  check('example_'+program+'_local_mock',await new Promise(r=>example.once('exit',r))===0);
 }
 // Full project ZIP must contain neither registry nor values nor credentials.
 const zip=Buffer.from(await(await fetch(base+'/api/v1/export',{headers:{Authorization:'Bearer '+management}})).arrayBuffer());await writeFile(path.join(root,'project.zip'),zip);
 const z=spawn('python3',['-c','import zipfile,sys; z=zipfile.ZipFile(sys.argv[1]); b=b"".join(z.read(n) for n in z.namelist()); assert sys.argv[2].encode() not in b and b"external/state" not in b and "在线批次".encode() not in b',path.join(root,'project.zip'),token],{stdio:'ignore'});check('export_no_tokens_registry_or_current_values',await new Promise(r=>z.once('exit',r))===0);
 const disk=await readFile(path.join(data,'external/state.json'),'utf8');check('disk_contains_hash_only',!disk.includes(token)&&!disk.includes(b.token));
 await req('external/apps','POST',{action:'update',app_id:'demo',enabled:false});await req('external/values','PUT',batch('denied'),401,token);check('disable_immediate_null',(await req('external/apps')).apps.find(a=>a.app_id==='demo').fields.progress.value===null);
 const rotated=await req('external/apps','POST',{action:'rotate',app_id:'demo'});await req('external/apps','POST',{action:'update',app_id:'demo',enabled:true});await req('external/status','GET',undefined,401,token);token=rotated.token;await writeFile(tokenFile,token,{mode:0o600});await req('external/values','PUT',batch('轮换模拟'),200,token);check('rotation_invalidates_old_credential',true);
 await req('external/apps','POST',{action:'revoke',app_id:'other'});await req('external/status','GET',undefined,401,b.token);check('revocation_invalidates_credential',true);
 // Rate test uses its own bucket so prior assertions do not distort burst limits.
 const rate=(await req('external/apps','POST',{action:'create',app_id:'rate',fields:{message:{type:'string'}}})).token;
 const burst=await Promise.all(Array.from({length:35},()=>fetch(base+'/api/v1/external/values',{method:'PUT',headers:{Authorization:'Bearer '+rate},body:JSON.stringify(batch('限流模拟'))})));
 check('burst_429_retry_after',burst.some(r=>r.status===429&&r.headers.get('retry-after'))&&burst.some(r=>r.status===200));
 // Offline no-service path, lock contention, stale-at-restart and Simple mode ingestion.
 await stop();
 const unchanged=await readFile(path.join(data,'external/state.json'));
 for(const response of ['HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n','']) {
  const fake=net.createServer(socket=>socket.once('data',()=>socket.end(response)));await new Promise(r=>fake.listen(0,'127.0.0.1',r));
  await writeFile(path.join(data,'instance.json'),JSON.stringify({address:'127.0.0.1:'+fake.address().port}));
  const rejected=await cli(['--app','demo','--token-file',tokenFile,'--stdin'],JSON.stringify(batch('不得离线重放')));
  await new Promise(r=>fake.close(r));check(response?'cli_http_error_no_offline_replay':'cli_ambiguous_disconnect_no_offline_replay',rejected.code!==0&&unchanged.equals(await readFile(path.join(data,'external/state.json'))));
 }
 await rm(path.join(data,'instance.json'));
 const offline=await Promise.all(Array.from({length:6},(_,i)=>cli(['--app','demo','--token-file',tokenFile,'--stdin'],JSON.stringify(batch('离线模拟'+i,1000)))));check('cli_offline_concurrent_atomic',offline.every(c=>c.code===0)&&new Set(offline.map(c=>JSON.parse(c.stdout).update_id)).size===6);
 await delay(1100);await start();check('restart_absolute_ttl',(await req('external/apps')).apps.find(a=>a.app_id==='demo').fields.message.status==='stale');
 await stop();await start('simple');c=await cli(['--app','demo','--token-file',tokenFile,'--stdin'],JSON.stringify(batch('简洁模拟',30000)));check('cli_simple_no_http',c.code===0);await stop();await start();check('restart_valid_snapshot_restored',(await req('external/apps')).apps.find(a=>a.app_id==='demo').fields.message.value==='简洁模拟');
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1600,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','ignore','pipe']});
 chrome.stderr.on('data',b=>chromeDiagnostics+=b.toString());
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null)throw new Error('Isolated Chrome exited before CDP: '+chromeDiagnostics.slice(-1500));return existsSync(path.join(root,'chrome/DevToolsActivePort'));});const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];const targets=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();ws=new WebSocket(targets.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));let next=0;const pending=new Map();ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(new Error(m.error.message)):p.resolve(m.result);}else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);});
 const send=(method,params={})=>new Promise((resolve,reject)=>{const id=++next;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));});
 async function evaluate(expression){const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;}
 async function click(text){await until(()=>evaluate(`(()=>{const e=Array.from(document.querySelectorAll('button')).find(e=>e.textContent.replace('⌘S','').trim()===${JSON.stringify(text)});return e&&!e.disabled;})()`));await evaluate(`Array.from(document.querySelectorAll('button')).find(e=>e.textContent.replace('⌘S','').trim()===${JSON.stringify(text)}).click()`);}
 async function clickScene(id,text){await until(()=>evaluate(`(()=>{const e=Array.from(document.querySelector('[data-scene-id="${id}"]').querySelectorAll('button')).find(e=>e.textContent===${JSON.stringify(text)});return e&&!e.disabled;})()`));await evaluate(`Array.from(document.querySelector('[data-scene-id="${id}"]').querySelectorAll('button')).find(e=>e.textContent===${JSON.stringify(text)}).click()`);}
 async function input(selector,value,event='input'){await evaluate(`(()=>{const e=document.querySelector(${JSON.stringify(selector)});e.value=${JSON.stringify(value)};e.dispatchEvent(new Event(${JSON.stringify(event)},{bubbles:true}));})()`);}
 await send('Runtime.enable');await send('Page.enable');await send('Page.navigate',{url:info.url});await until(()=>evaluate(`document.querySelector('.component-tile')!==null`));
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(e=>e.textContent.includes('external.text')).click()`);await until(async()=>(await req('project')).scene.components.some(c=>c.component==='external.text'));
 await click('第三方数据');await until(()=>evaluate(`document.querySelector('[aria-label="第三方数据"]')!==null`));
 await input('[aria-label="外部应用 ID"]','ui-demo');await input('[aria-label="外部应用名称"]','原创海风观测');await click('添加字段');await input('[aria-label="外部字段名"]','message');await click('创建应用');
 await until(()=>evaluate(`document.querySelector('[data-external-token]')?.textContent.length===64`));let uiToken=await evaluate(`document.querySelector('[data-external-token]').textContent`);
 check('chrome_create_app_declare_and_show_token_once',uiToken.length===64&&(await req('external/apps')).apps.some(a=>a.app_id==='ui-demo'));
 await click('我已保存，隐藏凭证');check('chrome_token_can_be_dismissed',!await evaluate(`document.querySelector('[data-external-token]')!==null`));
 const uiPush=await req('external/values','PUT',batch('原创海风观测：试验中',1000),200,uiToken);
 await until(()=>evaluate(`document.querySelector('[data-external-app="ui-demo"]')?.textContent.includes('正常')`));
 check('chrome_status_source_time_update_debug',await evaluate(`document.querySelector('[data-external-app="ui-demo"]')?.textContent.includes(${JSON.stringify(String(uiPush.update_id))})`));
 await evaluate(`document.querySelector('[data-external-app="ui-demo"] [data-external-key="message"] button').click()`);
 await until(()=>evaluate(`!document.querySelector('[aria-label="第三方数据"]')`));
 await until(async()=>(await req('project')).scene.components.find(c=>c.component==='external.text')?.bindings.value==='external.ui-demo.message');check('chrome_bind_selected_typed_component',true);
 await until(async()=>(await req('project')).data['external.ui-demo.message.status']==='stale');check('chrome_expiry_binding_null',(await req('project')).data['external.ui-demo.message']===null);
 await click('第三方数据');await until(()=>evaluate(`document.querySelector('[data-external-app="ui-demo"]')?.textContent.includes('已过期')`));
 await evaluate(`document.querySelector('[data-external-app="ui-demo"]').scrollIntoView({block:'center'})`);
 await writeFile(path.join(out,'ui-status.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`Array.from(document.querySelector('[data-external-app="ui-demo"]').querySelectorAll('button')).find(e=>e.textContent==='轮换凭证').click()`);
 await until(()=>evaluate(`document.querySelector('[data-external-token]')?.textContent.length===64`));let newUiToken=await evaluate(`document.querySelector('[data-external-token]').textContent`);await req('external/status','GET',undefined,401,uiToken);uiToken=newUiToken;check('chrome_rotate_invalidates_old',true);
 await click('我已保存，隐藏凭证');await evaluate(`Array.from(document.querySelector('[data-external-app="ui-demo"]').querySelectorAll('button')).find(e=>e.textContent==='编辑应用').click()`);
 await input('[aria-label="外部应用名称"]','海风模拟站');await click('保存应用');await until(async()=>(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').name==='海风模拟站');check('chrome_rename_and_edit_declaration',true);
 await evaluate(`document.querySelector('[aria-label="启用外部应用"]').click()`);await click('保存应用');await until(async()=>(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').enabled===false);await req('external/status','GET',undefined,401,uiToken);check('chrome_disable_rejects_token',true);
 await evaluate(`document.querySelector('[aria-label="启用外部应用"]').click()`);await click('保存应用');await until(async()=>(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').enabled===true);await req('external/values','PUT',batch('字段改型前模拟值'),200,uiToken);
 await input('[aria-label="外部字段类型"]','boolean','change');await click('保存应用');await until(async()=>(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').fields.message.declaration.type==='boolean');check('chrome_type_change_clears_old_value',(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').fields.message.value===null);
 await input('[aria-label="外部字段类型"]','string','change');await click('添加字段');await evaluate(`(()=>{const e=document.querySelectorAll('[aria-label="外部字段名"]')[1];e.value='pressure';e.dispatchEvent(new Event('input',{bubbles:true}));const t=document.querySelectorAll('[aria-label="外部字段类型"]')[1];t.value='number';t.dispatchEvent(new Event('change',{bubbles:true}));})()`);await input('[aria-label="字段单位"]','kPa');await click('保存应用');await until(async()=>(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').fields.pressure?.declaration.unit==='kPa');check('chrome_add_number_field_unit',true);
 await evaluate(`document.querySelectorAll('[aria-label="移除字段"]')[1].click()`);await click('保存应用');await until(async()=>!(await req('external/apps')).apps.find(a=>a.app_id==='ui-demo').fields.pressure);check('chrome_remove_field',true);
 await evaluate(`Array.from(document.querySelector('[data-external-app="ui-demo"]').querySelectorAll('button')).find(e=>e.textContent==='撤销应用').click()`);await until(()=>evaluate(`document.querySelector('[data-external-app="ui-demo"]')?.textContent.includes('已撤销')`));await req('external/status','GET',undefined,401,uiToken);check('chrome_revoke',true);
 await send('Page.reload');await until(()=>evaluate(`document.querySelector('.component-tile')!==null`));await click('第三方数据');await until(()=>evaluate(`document.querySelector('[aria-label="第三方数据"]')!==null`));check('chrome_refresh_cannot_recover_token',!await evaluate(`document.querySelector('[data-external-token]')!==null`));
 await evaluate(`document.querySelector('[aria-label="关闭第三方数据"]').click()`);
 // Two scenes keep independent binding choices; pushes leave playback selection untouched.
 let p=await req('project');const widget=p.scene.components.find(c=>c.component==='external.text');await req('scenes','POST',{revision:p.revision,action:'copy',id:'default',name:'独立观测'});p=await req('project');const copy=p.scenes.preview;const scene=p.scene;scene.components.find(c=>c.id===widget.id).bindings.value='external.demo.message';await req('layout','PUT',{revision:p.revision,scene});await until(async()=>{const s=await req('project');return s.valid_revision===s.revision;});p=await req('project');await req('apply','POST',{revision:p.revision});await until(async()=>(await req('project')).applied_revision===p.revision);
 await req('scenes','POST',{revision:p.revision,action:'preview',id:'default'});p=await req('project');check('multiscene_independent_external_bindings',p.scene.components.find(c=>c.id===widget.id).bindings.value==='external.ui-demo.message');
 await req('external/values','PUT',batch('多场景模拟数据'),200,token);check('push_does_not_switch_playback',(await req('project')).playback.current===p.playback.current);
 // HTTP 10 Hz updates are sampled by existing 12/2 fps loops, without extra frames.
 for(const [demo,fps] of [[true,12],[false,2]]) {
  await req('mode','POST',{demo});await delay(600);let prev=(await req('project')).frame_seq,count=0,accepted=0;const begin=performance.now();
  await Promise.all([
   (async()=>{while(performance.now()-begin<3000){const start=performance.now();await req('external/values','PUT',batch('节拍模拟'+accepted),200,token);accepted++;await delay(Math.max(1,100-(performance.now()-start)));}})(),
   (async()=>{while(performance.now()-begin<3000){const s=await req('project');if(s.frame_seq!==prev){count++;prev=s.frame_seq;}await delay(25);}})(),
  ]);
  const elapsed=(performance.now()-begin)/1000,measured=count/elapsed;pacing.push({target_fps:fps,measured_fps:measured,push_hz:accepted/elapsed});console.log('PACING',JSON.stringify(pacing.at(-1)));check('10hz_push_preserves_'+fps+'fps',measured>fps*.65&&measured<fps*1.35);check('sampling_consumption_'+fps+'fps',(await req('external/apps')).apps.find(a=>a.app_id==='demo').consumed_update_id>0);
 }
 check('no_browser_exceptions',errors.length===0);check('usb_remained_disabled',!(await req('project')).output.requested);
 const result={passed:checks.length,checks,pacing,browser_errors:errors,usb_disabled:true,synthetic_only:true};await writeFile(path.join(out,'integration.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
} finally {
 if(ws)ws.close();if(chrome&&chrome.exitCode===null&&chrome.signalCode===null){const p=new Promise(r=>chrome.once('exit',r));chrome.kill('SIGTERM');await p;}await stop();await rm(root,{recursive:true,force:true});
}
