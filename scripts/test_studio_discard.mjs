// Isolated management/API/Chrome acceptance; never discovers an existing instance.
import {spawn, spawnSync} from 'node:child_process';
import {mkdtemp,readFile,writeFile,mkdir,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';

const binary=path.resolve(process.argv[2]||'target/release/trofeo-studio');
const root=await mkdtemp(path.join(tmpdir(),'trofeo-discard-'));
const data=path.join(root,'data'), out=path.resolve('artifacts/discard-draft');
await mkdir(out,{recursive:true});
const checks=[],errors=[],consoleErrors=[];
let engine,chrome,ws,base,token,info,dialog,send,evaluate,chromeLog='';
const delay=ms=>new Promise(r=>setTimeout(r,ms));
const check=(name,value)=>{assert.ok(value,name);checks.push(name);console.log('PASS',name);};
async function until(fn){for(let i=0;i<200;i++){if(await fn())return;await delay(50);}throw new Error('Isolated acceptance timed out');}
async function api(route,method='GET',body,status=200,auth=token,extra={}){
 const r=await fetch(base+'/api/v1/'+route,{method,headers:{...(auth?{authorization:'Bearer '+auth}:{}),...(body?{'content-type':'application/json'}:{}),...extra},body:body?JSON.stringify(body):undefined});
 const text=await r.text();assert.equal(r.status,status,route+': '+text.slice(0,300));return text&&r.headers.get('content-type')?.includes('application/json')?JSON.parse(text):text;
}
async function start(){
 const env={...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agents')};
 for(const p of ['KIMI','CLAUDE','CODEX','CURSOR','DSH'])delete env['TROFEO_'+p+'_SESSIONS'];
 engine=spawn(binary,['serve','--data-dir',data,'--mode','webserver','--demo','--no-usb'],{stdio:'ignore',env});
 await until(async()=>{
  const file=path.join(data,'instance.json');if(!existsSync(file))return false;
  const text=await readFile(file,'utf8');if(!text)return false;
  info=JSON.parse(text);return info.pid===engine.pid;
 });
 const u=new URL(info.url);base=u.origin;token=new URLSearchParams(u.hash.slice(1)).get('token');
 await until(async()=>{const s=await api('project');return s.valid_revision===s.revision;});
}
async function stop(){if(engine&&engine.exitCode===null&&engine.signalCode===null){const done=new Promise(r=>engine.once('exit',r));engine.kill('SIGINT');await done;}}
async function files(){return Promise.all(['draft.zip','project.zip','applied.zip'].map(p=>existsSync(path.join(data,p))?readFile(path.join(data,p)):null));}
async function unchanged(before,snapshots){const s=await api('project');for(const k of ['revision','source','scripts','assets','scenes','saved_revision','applied_revision'])assert.deepEqual(s[k],before[k],k);assert.deepEqual(await files(),snapshots);}
async function valid(){await until(async()=>{const s=await api('project');return s.valid_revision===s.revision;});return api('project');}
async function recovered(){
 const r=await fetch(base+'/api/v1/export',{headers:{authorization:'Bearer '+token}});assert.equal(r.status,200);
 const bytes=Buffer.from(await r.arrayBuffer());
 await until(async()=>existsSync(path.join(data,'draft.zip'))&&bytes.equals(await readFile(path.join(data,'draft.zip'))));
}
async function action(action,id='',extra={}){const s=await api('project');await api('scenes','POST',{revision:s.revision,action,id,...extra});return valid();}
async function edit(marker){const s=await api('project');return api('project','PUT',{revision:s.revision,source:s.source+'\n# '+marker,scripts:{...s.scripts,'text.lua':s.scripts['text.lua']+'\n-- '+marker}});}
async function discard(accept){
 dialog=null;
 const click=send('Runtime.evaluate',{expression:`Array.from(document.querySelectorAll('.top-actions button')).find(b=>b.textContent.includes('放弃现在草稿')).click()`});
 await until(()=>dialog);check('explicit_chinese_confirmation_'+checks.length,dialog.message.includes('所有场景、脚本、资源、绑定')&&dialog.message.includes('无法撤销'));
 await send('Page.handleJavaScriptDialog',{accept});await click;
}
try {
 await start();await api('save','POST');let s=await api('project'), snapshots=await files();
 await api('discard-draft','POST',{revision:s.revision},401,null);
 await unchanged(s,snapshots);check('management_auth_required_no_mutation',true);
 await api('discard-draft','POST',{revision:s.revision},403,token,{origin:'http://invalid.example'});
 await unchanged(s,snapshots);check('origin_guard_no_mutation',true);
 await api('discard-draft','POST',{revision:s.revision},422);
 await unchanged(s,snapshots);check('no_applied_version_no_mutation',true);
 for(const body of [{},{revision:'1'},{revision:-1},{revision:1,extra:true}])await api('discard-draft','POST',body,422);
 await unchanged(s,snapshots);check('typed_revision_boundary_no_mutation',true);
 const ext=await api('external/apps','POST',{action:'create',app_id:'discard-test',fields:{message:{type:'string'}}});
 await api('discard-draft','POST',{revision:s.revision},403,ext.token);
 await unchanged(s,snapshots);check('external_credential_cannot_discard',true);

 // Headless browser is a new, isolated profile with no external networking.
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1800,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','ignore','pipe']});
 chrome.stderr.on('data',b=>chromeLog+=b);
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null)throw new Error(chromeLog);return existsSync(path.join(root,'chrome/DevToolsActivePort'));});
 const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];
 const tabs=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();
 ws=new WebSocket(tabs.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));
 let id=0;const pending=new Map();
 ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(new Error(m.error.message)):p.resolve(m.result);}else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);else if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')consoleErrors.push(m.params.args.map(a=>a.value||a.description).join(' '));else if(m.method==='Page.javascriptDialogOpening')dialog=m.params;});
 send=(method,params={})=>new Promise((resolve,reject)=>{const n=++id;pending.set(n,{resolve,reject});ws.send(JSON.stringify({id:n,method,params}));});
 evaluate=async(expression)=>{const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;};
 await send('Runtime.enable');await send('Page.enable');await send('Page.navigate',{url:info.url});
 await until(()=>evaluate(`document.querySelector('.top-actions button[title*="尚无已应用"]')?.disabled`));
 check('ui_no_applied_disabled',true);

 // Two scenes, shared assets, manual bindings and independent preview/default.
 s=await action('copy','default',{name:'保留的第二场景'});const second=s.scenes.preview;
 s=await action('preview','default');
 const png=await readFile('studio-app/src-tauri/icons/icon.png');
 let response=await fetch(base+'/api/v1/assets?revision='+s.revision+'&name=original.png',{method:'POST',headers:{authorization:'Bearer '+token},body:png});assert.equal(response.status,200,await response.text());
 s=await valid();await api('save','POST');await api('apply','POST',{revision:s.revision});
 await until(async()=>(await api('project')).applied_revision===s.revision);
 await api('playback','POST',{scene:second,hold:true});
 await until(async()=>(await api('project')).playback.current===second);
 const applied=await readFile(path.join(data,'applied.zip'));const expected=await api('project');
 // Browser WS supplies preview clients for continuous live frames, USB stays off.
 await until(async()=>(await api('project')).preview_clients>0);
 await edit('saved but unapplied');await valid();await api('save','POST');
 await action('delete',second);await edit('unsaved server draft');s=await valid();await recovered();
 snapshots=await files();
 await api('discard-draft','POST',{revision:s.revision-1},409);
 await unchanged(s,snapshots);check('revision_conflict_no_mutation',true);
 const before=await api('project');const playback=await readFile(path.join(data,'playback.json'));
 const restored=await api('discard-draft','POST',{revision:s.revision});
 check('clean_saved_applied_state',restored.revision===s.revision+1&&restored.saved_revision===restored.revision&&restored.applied_revision===restored.revision&&restored.valid_revision===restored.revision);
 for(const k of ['source','scripts','assets','scenes'])assert.deepEqual(restored[k],expected[k],k);
 check('all_scenes_scripts_assets_bindings_restored',restored.scenes.scenes.length===2&&restored.assets.includes('original.png'));
 for(const k of ['playback','display','audio_enabled','output','runtime','demo'])assert.deepEqual(restored[k],before[k],k);
 assert.ok(applied.equals(await readFile(path.join(data,'applied.zip'))));assert.ok(playback.equals(await readFile(path.join(data,'playback.json'))));
 check('applied_bytes_playback_mode_display_audio_output_unchanged',true);
 const zip=spawnSync('python3',['-c',`import sys,zipfile,pathlib\np=pathlib.Path(sys.argv[1])\na=zipfile.ZipFile(p/'applied.zip')\nfor name in ['draft.zip','project.zip']:\n b=zipfile.ZipFile(p/name)\n assert a.namelist()==b.namelist()\n for f in a.namelist(): assert a.read(f)==b.read(f),f\na=zipfile.ZipFile(p/'applied.zip')\nfor f in a.namelist():\n if f=='project.toml': target=p/'workspace/project.toml'\n elif f=='scenes.json':\n  import json\n  assert json.loads(a.read(f))==json.loads((p/'workspace/scenes.json').read_bytes()); continue\n else: target=p/'workspace'/f\n assert target.read_bytes()==a.read(f),f`,data],{encoding:'utf8'});
 assert.equal(zip.status,0,zip.stderr);check('snapshot_and_workspace_full_content_consistency',true);
 await delay(2300);assert.ok(applied.equals(await readFile(path.join(data,'applied.zip'))));check('recovery_cadence_cannot_restore_discarded_content',(await api('project')).saved_revision===(await api('project')).revision);
 const seq=before.frame_seq;await until(async()=>(await api('project')).frame_seq>seq);check('live_frames_continue_without_apply',true);

 // Local-only, unvalidated Lua must never be flushed by discard or by cancellation.
 await until(()=>evaluate(`Array.from(document.querySelectorAll('.top-actions button')).some(b=>b.textContent.includes('放弃现在草稿')&&!b.disabled)`));
 await evaluate(`window.discardDocumentIdentity='same-document';window.discardCalls=[];window.originalFetch=window.fetch;window.fetch=(...args)=>{window.discardCalls.push({url:String(args[0]),method:args[1]?.method||'GET'});return window.originalFetch(...args);};Array.from(document.querySelectorAll('button')).find(b=>b.textContent.includes('新建 Lua 组件')).click()`);
 await until(()=>evaluate(`document.querySelector('.statusbar')?.textContent.includes('源码待验证') || document.querySelector('.cm-content')?.textContent.includes('我的组件')`));
 const dirty=await evaluate(`document.querySelector('.cm-content').textContent`);s=await api('project');snapshots=await files();
 await discard(false);await unchanged(s,snapshots);
 check('ui_cancel_preserves_local_and_server_draft',dirty===await evaluate(`document.querySelector('.cm-content').textContent`));
 check('ui_cancel_sends_no_discard_or_flush',await evaluate(`!window.discardCalls.some(c=>c.url.endsWith('/discard-draft')||c.method==='PUT')`));
 // With local edits, polling keeps this editor revision. A second client advances it.
 await edit('other client');await valid();await recovered();s=await api('project');snapshots=await files();
 await discard(true);await until(()=>evaluate(`document.querySelector('.error-banner')?.textContent.includes('恢复冲突')`));
 await unchanged(s,snapshots);check('ui_conflict_message_preserves_local_code',dirty===await evaluate(`document.querySelector('.cm-content').textContent`));
 // Reconcile this fixture's browser revision, then create local-only code again.
 // The reload here belongs to the fixture setup; the successful operation below cannot reload.
 await send('Page.reload');await until(()=>evaluate(`document.querySelector('.connection')?.textContent.includes('本地运行时')`));
 await evaluate(`window.discardDocumentIdentity='same-document';window.discardCalls=[];window.originalFetch=window.fetch;window.fetch=(...args)=>{window.discardCalls.push({url:String(args[0]),method:args[1]?.method||'GET'});return window.originalFetch(...args);};Array.from(document.querySelectorAll('button')).find(b=>b.textContent.includes('新建 Lua 组件')).click()`);
 await until(()=>evaluate(`document.querySelector('.cm-content')?.textContent.includes('我的组件')`));
 await writeFile(path.join(out,'ui-before.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await discard(true);await until(()=>evaluate(`document.querySelector('.toast')?.textContent.includes('已放弃草稿并恢复成已应用')`));
 check('ui_success_without_reload',await evaluate(`window.discardDocumentIdentity==='same-document'`));
 check('ui_does_not_submit_unvalidated_code',await evaluate(`!window.discardCalls.some(c=>c.method==='PUT')`));
 const clean=await evaluate(`({code:document.querySelector('.cm-content').textContent,dirty:document.querySelector('.save-dot').classList.contains('dirty'),status:document.querySelector('.preview-mode').textContent})`);
 assert.ok(!clean.code.includes('你好，Trofeo')&&!clean.dirty&&clean.status.includes('与屏幕版本一致'),JSON.stringify(clean));check('ui_clears_local_script_and_dirty_state',true);
 s=await api('project');await evaluate(`document.querySelector('[title="撤销布局"]').click()`);await delay(250);check('ui_clears_discarded_undo_history',(await api('project')).revision===s.revision);
 await writeFile(path.join(out,'ui-restored.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 check('ui_and_api_keep_usb_disabled',!s.output.requested&&!s.audio_enabled&&s.runtime.mode==='webserver');

 // Restore after isolated restart must remain clean; corrupt only a hidden applied
 // scene to exercise HTTP validation failure without any valid restore writes.
 await send('Page.navigate',{url:'about:blank'});await stop();
 await start();s=await api('project');check('restart_retains_clean_saved_applied_state',s.revision===s.saved_revision&&s.revision===s.applied_revision&&s.scenes.scenes.length===2);await stop();
 const corrupt=spawnSync('python3',['-c',`import sys,zipfile,json,os\np=sys.argv[1];z=zipfile.ZipFile(p+'/applied.zip');files={n:z.read(n) for n in z.namelist()};s=json.loads(files['scenes.json']);s['scenes'][1]['source']='broken = [';files['scenes.json']=json.dumps(s).encode();z.close()\nwith zipfile.ZipFile(p+'/bad.zip','w',zipfile.ZIP_DEFLATED) as z:\n for n,b in files.items():z.writestr(n,b)\nos.replace(p+'/bad.zip',p+'/applied.zip')\n# Boot into the valid default so the invalid hidden scene remains testable.\nos.remove(p+'/playback.json')`,data],{encoding:'utf8'});assert.equal(corrupt.status,0,corrupt.stderr);
 await start();s=await api('project');snapshots=await files();await api('discard-draft','POST',{revision:s.revision},422);await unchanged(s,snapshots);check('invalid_nonpreview_applied_scene_no_mutation',true);
 // Browser failure feedback uses the real failing API, preserving unvalidated code.
 await send('Page.navigate',{url:info.url});await until(()=>evaluate(`document.querySelector('.connection')?.textContent.includes('本地运行时')`));
 await evaluate(`Array.from(document.querySelectorAll('button')).find(b=>b.textContent.includes('新建 Lua 组件')).click()`);await until(()=>evaluate(`document.querySelector('.cm-content')?.textContent.includes('我的组件')`));
 const failedCode=await evaluate(`document.querySelector('.cm-content').textContent`);
 await discard(true);await until(()=>evaluate(`document.querySelector('.error-banner')?.textContent.includes('恢复失败')`));await unchanged(s,snapshots);check('ui_validation_failure_retains_code',failedCode===await evaluate(`document.querySelector('.cm-content').textContent`));
 check('zero_browser_exceptions',errors.length===0);check('zero_browser_console_errors',consoleErrors.length===0);
 const result={passed:checks.length,checks,browser_errors:errors,console_errors:consoleErrors,usb_disabled:true,audio_disabled:true,temporary_data:true,real_app_contacted:false};
 await writeFile(path.join(out,'integration.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
} finally {
 if(ws)ws.close();
 for(const child of [chrome])if(child&&child.exitCode===null&&child.signalCode===null){const done=new Promise(r=>child.once('exit',r));child.kill('SIGTERM');await done;}
 await stop();await rm(root,{recursive:true,force:true});
}
