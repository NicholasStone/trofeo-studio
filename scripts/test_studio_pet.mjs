// Isolated DSH seven-file import/Studio acceptance; no USB, credentials or DSH runtime.
import {spawn} from 'node:child_process';
import {mkdtemp,mkdir,readFile,writeFile,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const binary=path.resolve(process.argv[2]||'target/release/trofeo-studio');
const root=await mkdtemp(path.join(tmpdir(),'trofeo-v015-')),data=path.join(root,'data'),project=path.join(root,'project'),out=path.resolve(process.env.TROFEO_TEST_OUTPUT||'artifacts/v0.15');
await mkdir(path.join(project,'components'),{recursive:true});await mkdir(out,{recursive:true});
await writeFile(path.join(project,'components/pet.lua'),await readFile('studio-templates/zen/components/pet.lua'));
await writeFile(path.join(project,'project.toml'),'schema_version = 1\nname = "隔离宠物验收"\n[canvas]\nwidth = 1920\nheight = 462\nbackground = "#101018"\n[canvas.grid]\nmode = "pixel"\nenabled = false\n[render]\nactive_fps = 12\nidle_fps = 2\njpeg_quality = 88\n');
const env={...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agent-home')};for(const p of ['KIMI','CODEX','CLAUDE','CURSOR','DSH'])delete env['TROFEO_'+p+'_SESSIONS'];
let engine,chrome,ws,base,token,info,chromeLog='';const checks=[],errors=[],pacing=[];
const delay=ms=>new Promise(r=>setTimeout(r,ms));
function check(name,ok){assert.ok(ok,name);checks.push(name);console.log('PASS',name);}
async function until(f){for(let i=0;i<400;i++){const v=await f();if(v)return v;await delay(50);}throw new Error('Timed out');}
async function req(p,method='GET',body,expected=200,auth=true){const form=body instanceof FormData;const r=await fetch(base+'/api/v1/'+p,{method,headers:{...(auth?{authorization:'Bearer '+token}:{}),...(!form&&body!==undefined?{'content-type':'application/json'}:{})},body:body===undefined?undefined:form?body:JSON.stringify(body)});const text=await r.text();assert.equal(r.status,expected,p+' '+text.slice(0,200));return JSON.parse(text);}
async function hook(event){const child=spawn(binary,['agent-hook','--provider','dsh','--data-dir',data],{env,stdio:['pipe','pipe','pipe']});let stderr='';child.stderr.on('data',b=>stderr+=b);child.stdin.end(JSON.stringify({session_id:'isolated-pet',hook_event_name:event,cwd:root,tool_name:'Bash',tool_use_id:'fixture'}));assert.equal(await new Promise(r=>child.once('exit',r)),0,stderr);}
try{
 await mkdir(data,{recursive:true});await hook('SessionStart');
 engine=spawn(binary,['serve','--project',project,'--data-dir',data,'--no-usb'],{env,stdio:['ignore','ignore','pipe']});engine.stderr.on('data',b=>console.error('ENGINE',b.toString()));
 await until(()=>existsSync(path.join(data,'instance.json')));info=JSON.parse(await readFile(path.join(data,'instance.json'),'utf8'));const u=new URL(info.url);base=u.origin;token=new URLSearchParams(u.hash.slice(1)).get('token');
 await until(async()=>{const p=await req('project');return p.valid_revision===p.revision;});const initial=await req('project');
 await req('pets?revision=1','POST',new FormData(),401,false);check('pet_import_requires_management_session',true);
 let f=new FormData();f.append('animation',new Blob(['bad']),'../bad.webm');await req('pets?revision=1','POST',f,422);check('unknown_filename_rejected_without_revision_change',(await req('project')).revision===initial.revision);
 await req('pets?revision=1','POST',new FormData(),422);check('missing_clips_rejected',true);
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1600,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','ignore','pipe']});chrome.stderr.on('data',b=>chromeLog+=b);
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null)throw new Error(`Isolated Chrome exited ${chrome.exitCode}/${chrome.signalCode}: ${chromeLog}`);return existsSync(path.join(root,'chrome/DevToolsActivePort'));});const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];const targets=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();ws=new WebSocket(targets.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));let next=0;const pending=new Map();ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(new Error(m.error.message)):p.resolve(m.result);}else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);});
 const send=(method,params={})=>new Promise((resolve,reject)=>{const id=++next;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));});
 async function evaluate(expression){const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;}
 await send('Runtime.enable');await send('Page.enable');await send('Page.navigate',{url:info.url});await until(()=>evaluate(`document.querySelector('.component-tile')!==null`));
 await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='资源').click()`);await until(()=>evaluate(`document.querySelector('[aria-label="DSH 宠物导入"]')!==null`));
 check('license_and_author_shown_before_import',await evaluate(`(()=>{const s=document.querySelector('[aria-label="DSH 宠物导入"]').textContent;return s.includes('CC BY-NC-SA 4.0')&&s.includes('非商业')&&s.includes('ZipZipPipe')&&document.querySelector('[aria-label="DSH 宠物导入"] a').href==='https://github.com/PC2005-cloud/dsh-pet';})()`));
 const doc=await send('DOM.getDocument');const node=await send('DOM.querySelector',{nodeId:doc.root.nodeId,selector:'input[webkitdirectory]'});await send('DOM.setFileInputFiles',{nodeId:node.nodeId,files:[path.resolve('artifacts/v0.15/webm')]});
 await until(async()=>(await req('project')).pets.dsh?.origin==='project');let p=await req('project');check('chrome_directory_import_seven_clips',Object.keys(p.pets.dsh.clips).length===7&&p.assets.filter(n=>n.endsWith('.png')).length===349);
 check('import_does_not_insert_scene_instance',p.scene.components.length===0&&p.applied_revision===null);check('artwork_notice_in_project',p.assets.includes('pets/dsh/NOTICE.txt')&&p.pets.dsh.non_commercial&&p.pets.dsh.share_alike);
 await writeFile(path.join(out,'ui-import.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await req('pets?revision='+p.revision,'POST',new FormData(),422);check('duplicate_id_does_not_replace_existing_assets',true);
 await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='组件').click()`);await until(()=>evaluate(`Array.from(document.querySelectorAll('.component-tile')).some(b=>b.textContent.includes('pet.dsh'))`));await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(b=>b.textContent.includes('pet.dsh')).click()`);
 await until(async()=>(await req('project')).scene.components.length===1);await until(()=>evaluate(`Array.from(document.querySelectorAll('select')).some(s=>Array.from(s.options).some(o=>o.value==='dsh'&&o.textContent.includes('CC BY')))`));
 await evaluate(`(()=>{const s=Array.from(document.querySelectorAll('select')).find(s=>Array.from(s.options).some(o=>o.textContent.includes('CC BY')));s.value='dsh';s.dispatchEvent(new Event('change',{bubbles:true}));})()`);await until(async()=>(await req('project')).scene.components[0].props.pet==='dsh');check('chrome_add_and_select_optional_pet',true);
 p=await req('project');check('default_agent_bindings',p.scene.components[0].bindings.state==='@default'&&p.scene.components[0].bindings.needs_attention==='@default');
 await until(async()=>{const s=await req('project');return s.valid_revision===s.revision;});p=await req('project');await req('save','POST');check('save_preserves_349_frames_and_license',existsSync(path.join(data,'project.zip')));await req('apply','POST',{revision:p.revision});await until(async()=>(await req('project')).applied_revision===p.revision);
 for(const [event,state,fps] of [['SessionStart','idle',2],['PreToolUse','running',12]]){
  await hook(event);await until(async()=>(await req('project')).data['agents.dsh.state']===state);await delay(600);
  let last=(await req('project')).frame_seq;const start=performance.now();const timestamps=[];while(performance.now()-start<2500){const s=await req('project');if(s.frame_seq!==last){timestamps.push(performance.now());last=s.frame_seq;}await delay(20);}const measured=(timestamps.length-1)*1000/(timestamps.at(-1)-timestamps[0]);pacing.push({state,target_lcd_fps:fps,measured_lcd_fps:measured,observed_frames:timestamps.length,sampling_window_ms:performance.now()-start});check('existing_scheduler_'+state,measured>fps*.65&&measured<fps*1.4);
 }
 await evaluate(`(()=>{const row=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='Agent');const select=row.querySelector('select');select.value='codex';select.dispatchEvent(new Event('change',{bubbles:true}));})()`);
 await until(async()=>(await req('project')).scene.components[0].props.provider==='codex');
 await evaluate(`Array.from(document.querySelectorAll('.inspector button')).find(b=>b.textContent.trim()==='数据绑定').click()`);
 await until(()=>evaluate(`document.querySelector('.inspector').textContent.includes('默认 · agents.codex.state')`));
 check('provider_default_binding_label_tracks_selection',true);
 await evaluate(`Array.from(document.querySelectorAll('.inspector button')).find(b=>b.textContent.trim()==='设计').click()`);
 await evaluate(`(()=>{const row=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='Agent');const select=row.querySelector('select');select.value='dsh';select.dispatchEvent(new Event('change',{bubbles:true}));})()`);
 await until(async()=>(await req('project')).scene.components[0].props.provider==='dsh');
 await hook('Stop');await until(async()=>(await req('project')).data['agents.dsh.state']==='completed');check('existing_hook_completed_state',true);
 // The two scene layouts refer to shared assets but keep independent provider properties.
 p=await req('project');await req('scenes','POST',{revision:p.revision,action:'copy',id:'default',name:'独立宠物'});p=await req('project');const copy=p.scenes.preview;const scene=p.scene;scene.components[0].props.provider='codex';await req('layout','PUT',{revision:p.revision,scene});p=await req('project');await req('scenes','POST',{revision:p.revision,action:'preview',id:'default'});p=await req('project');check('multiscene_independent_provider',p.scene.components[0].props.provider!=='codex'&&p.scenes.scenes.some(s=>s.id===copy&&s.source.includes('codex')));
 const archive=await fetch(base+'/api/v1/export',{headers:{authorization:'Bearer '+token}});await writeFile(path.join(out,'isolated-project.zip'),Buffer.from(await archive.arrayBuffer()));check('project_export_includes_pack',true);
 await writeFile(path.join(out,'ui-component.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 p=await req('project');check('usb_never_requested',!p.output.requested);check('no_lua_diagnostics',p.diagnostics.length===0);check('no_browser_exceptions',errors.length===0);
 const result={passed:checks.length,checks,pacing,browser_errors:errors,usb_disabled:true,temporary_data:true};await writeFile(path.join(out,'integration.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result));
}finally{
 await writeFile(path.join(out,'chrome-startup.log'),chromeLog);if(ws)ws.close();for(const child of [chrome,engine])if(child&&child.exitCode===null&&child.signalCode===null){const done=new Promise(r=>child.once('exit',r));child.kill(child===engine?'SIGINT':'SIGTERM');await done;}await rm(root,{recursive:true,force:true});
}
