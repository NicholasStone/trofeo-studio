// Default DSH acceptance: isolated profiles/data only; never discovers a live instance.
import {spawn, spawnSync} from 'node:child_process';
import {mkdtemp, mkdir, readFile, writeFile, rm, cp} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const binary = path.resolve(process.argv[2] || 'target/release/trofeo-studio');
const root = await mkdtemp(path.join(tmpdir(), 'trofeo-default-dsh-'));
const data = path.join(root, 'data'), project = path.join(root, 'legacy'), out = path.resolve(process.env.TROFEO_TEST_OUTPUT||'artifacts/default-dsh-pet');
await mkdir(out, {recursive:true});
await cp('studio-templates/zen', project, {recursive:true});
const legacy = (await readFile(path.join(project,'components/pet.lua'),'utf8')).replace('label="宠物素材",default="dsh"','label="宠物素材",default=""');
await writeFile(path.join(project,'components/pet.lua'), legacy);
const checks=[], errors=[], consoleErrors=[];
let engine, chrome, ws, info, base, token, chromeLog='', engineLog='', send, evaluate, pageLoaded=false;
const delay = ms => new Promise(r=>setTimeout(r,ms));
const check = (name,value) => {assert.ok(value,name);checks.push(name);console.log('PASS',name);};
async function until(fn) {for(let i=0;i<400;i++){if(await fn())return;await delay(50);}throw new Error('Default DSH acceptance timed out');}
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
async function navigate(){const url=new URL(info.url);url.searchParams.set('acceptance_nav',String(Date.now()));pageLoaded=false;await send('Page.navigate',{url:url.href});await until(()=>pageLoaded);await until(()=>evaluate(`Array.from(document.querySelectorAll('.component-tile')).some(b=>b.textContent.includes('pet.dsh'))`));}
async function addPet(){await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(b=>b.textContent.includes('pet.dsh')).click()`);await until(async()=>(await api('project')).scene.components.some(c=>c.component==='pet.dsh'));return valid();}
async function setPet(id){await evaluate(`(()=>{const s=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='宠物素材').querySelector('select');s.value=${JSON.stringify(id)};s.dispatchEvent(new Event('change',{bubbles:true}));})()`);await until(async()=>(await api('project')).scene.components.find(c=>c.component==='pet.dsh').props.pet===id);return valid();}
async function saveApply(){const p=await valid();await api('save','POST');await api('apply','POST',{revision:p.revision});await until(async()=>(await api('project')).applied_revision===p.revision);await until(async()=>!!(await api('project')).frame_seq);}
async function snapshot(name){const r=await fetch(base+'/api/v1/snapshot',{headers:{authorization:'Bearer '+token}});assert.equal(r.status,200);const bytes=Buffer.from(await r.arrayBuffer());assert.ok(bytes.length>5000);await writeFile(path.join(out,name),bytes);}
async function captureUI(name){await until(()=>evaluate(`!!document.querySelector('.connection .online')&&!document.querySelector('.save-dot.dirty')`));await evaluate(`Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='宠物素材')?.scrollIntoView({block:'center'})`);await writeFile(path.join(out,name),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));}
async function archive(name){const r=await fetch(base+'/api/v1/export',{headers:{authorization:'Bearer '+token}});assert.equal(r.status,200);const file=path.join(root,name);await writeFile(file,Buffer.from(await r.arrayBuffer()));return file;}
try {
 await start(true);let p=await api('project');const original=p.scene.components;
 check('legacy_project_no_auto_pet_save_or_apply',!original.some(c=>c.component==='pet.dsh')&&p.applied_revision===null&&!existsSync(path.join(data,'project.zip')));
 check('legacy_script_bytes_preserved',p.scripts['pet.lua']===legacy);
 check('legacy_descriptor_default_dsh',p.components['pet.dsh'].properties.pet.default==='dsh');
 check('default_catalog_and_no_project_asset_copy',p.pets.dsh.origin==='builtin'&&p.pets['builtin:dsh'].origin==='builtin'&&p.assets.length===0);
 const expected=JSON.parse(await readFile('studio-assets/pets/dsh/manifest.json','utf8'));
 check('builtin_motion_groups_match_manifest_and_removed_action_absent',Object.keys(p.pets['builtin:dsh'].clips).length===Object.keys(expected.clips).length&&Object.entries(expected.clips).every(([a,c])=>p.pets['builtin:dsh'].clips[a].frames===c.frames&&JSON.stringify(p.pets['builtin:dsh'].clips[a].crop)===JSON.stringify(c.crop))&&Object.values(p.pets['builtin:dsh'].groups).flat().length===Object.keys(expected.clips).length&&!p.pets['builtin:dsh'].clips.thinking_deep&&!Object.values(p.pets['builtin:dsh'].groups).flat().includes('thinking_deep'));
 const embedded=await fetch(base+'/api/v1/assets/pets/@builtin/dsh/idle/000.png',{headers:{authorization:'Bearer '+token}});
 check('builtin_asset_endpoint_serves_exact_frame',embedded.status===200&&Buffer.from(await embedded.arrayBuffer()).equals(await readFile('studio-assets/pets/dsh/idle/000.png')));
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--disable-background-networking','--disable-component-update','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost','--no-first-run','--no-default-browser-check','--window-size=1800,1100','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:['ignore','ignore','pipe']});
 chrome.stderr.on('data',b=>chromeLog+=b);
 await until(()=>{if(chrome.exitCode!==null||chrome.signalCode!==null)throw new Error(chromeLog);return existsSync(path.join(root,'chrome/DevToolsActivePort'));});
 const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];
 const tabs=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();
 ws=new WebSocket(tabs.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(r=>ws.addEventListener('open',r,{once:true}));let id=0;const pending=new Map();
 ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const q=pending.get(m.id);pending.delete(m.id);m.error?q.reject(new Error(m.error.message)):q.resolve(m.result);}else if(m.method==='Page.loadEventFired')pageLoaded=true;else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);else if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')consoleErrors.push(m.params.args.map(a=>a.value||a.description).join(' '));});
 send=(method,params={})=>new Promise((resolve,reject)=>{const n=++id;pending.set(n,{resolve,reject});ws.send(JSON.stringify({id:n,method,params}));});
 evaluate=async expression=>{const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,JSON.stringify(r.exceptionDetails));return r.result.value;};
 await send('Runtime.enable');await send('Page.enable');await navigate();p=await addPet();
 check('legacy_new_component_immediately_defaults_dsh',p.scene.components.length===original.length+1&&p.scene.components.at(-1).props.pet==='dsh'&&p.diagnostics.length===0);
 assert.deepEqual(p.scene.components.slice(0,-1),original);check('existing_instances_and_legacy_lua_unchanged',p.scripts['pet.lua']===legacy);
 check('chrome_default_option_no_import_prompt',await evaluate(`(()=>{const s=Array.from(document.querySelectorAll('.property-row')).find(e=>e.querySelector('span')?.textContent.trim()==='宠物素材').querySelector('select');return s.value==='dsh'&&s.selectedOptions[0].textContent.includes('内置默认')&&!s.selectedOptions[0].textContent.includes('请在资源页');})()`));
 await snapshot('legacy-added-default.png');
 await api('template','POST',{revision:p.revision,blank:true});await valid();await navigate();p=await addPet();
 check('new_blank_project_component_defaults_dsh',p.scene.components.length===1&&p.scene.components[0].props.pet==='dsh'&&p.assets.length===0&&p.diagnostics.length===0);
 await saveApply();await snapshot('new-project-default.png');
 const zip=await archive('builtin.zip');const inspect=spawnSync('python3',['-c','import sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); assert not any(n.startswith("assets/") for n in z.namelist()); assert b\'pet = "dsh"\' in z.read("project.toml")',zip],{encoding:'utf8'});
 check('saved_export_stores_selection_without_builtin_frames',inspect.status===0);
 await captureUI('ui-default.png');
 await stop();await start();p=await api('project');check('default_save_apply_restart_usable',p.scene.components[0].props.pet==='dsh'&&p.assets.length===0&&p.applied_revision!==null&&p.diagnostics.length===0);await navigate();await snapshot('restarted-default.png');
 await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='资源').click()`);
 await until(()=>evaluate(`document.querySelector('[aria-label="DSH 宠物导入"]')!==null`));
 check('chrome_license_source_and_recovery_instructions',await evaluate(`(()=>{const e=document.querySelector('[aria-label="DSH 宠物导入"]');return ['CC BY-NC-SA 4.0','非商业','相同方式共享','ZipZipPipe','PC2005-cloud','恢复内置版','同名 dsh'].every(s=>e.textContent.includes(s))&&e.querySelector('a').href==='https://github.com/PC2005-cloud/dsh-pet';})()`));
 const files=['待机呼吸休闲','工作状态-思考冒泡','工作状态-忙碌点按','工作状态-清点归档','工作状态-原地踱步张望','工作状态-雀跃庆祝','工作状态-垂头叹气冒汗'];
 const form=new FormData();for(const name of files)form.append('animation',new Blob([await readFile('artifacts/v0.15/webm/'+name+'.webm')]),name+'.webm');
 p=await api('project');await api('pets?revision='+p.revision+'&id=dsh&fps=3','POST',form);p=await valid();
 check('explicit_same_name_import_overrides_alias_without_overwriting_builtin',p.pets.dsh.origin==='project'&&p.pets.dsh.clips.working.fps===3&&p.pets['builtin:dsh'].clips.working.fps===6&&p.scene.components.length===1&&p.scene.components[0].props.pet==='dsh');
 const userAssets=[...p.assets];await saveApply();await stop();await start();p=await api('project');
 check('same_name_user_priority_persists_after_restart',p.pets.dsh.origin==='project'&&p.pets.dsh.clips.working.fps===3&&p.scene.components[0].props.pet==='dsh'&&p.diagnostics.length===0);
 await navigate();await evaluate(`Array.from(document.querySelectorAll('.side-tabs button')).find(b=>b.textContent.trim()==='图层').click()`);
 // Select the persisted instance through the canvas list when restoring a page.
 await evaluate(`Array.from(document.querySelectorAll('.layer-row')).find(e=>e.textContent.includes('透明宠物'))?.click()`);
 await until(()=>evaluate(`Array.from(document.querySelectorAll('.property-row')).some(e=>e.querySelector('span')?.textContent.trim()==='宠物素材')`));
 p=await setPet('builtin:dsh');check('chrome_restore_fixed_builtin_keeps_user_assets',JSON.stringify(p.assets)===JSON.stringify(userAssets)&&p.pets.dsh.origin==='project'&&p.diagnostics.length===0);
 await saveApply();await snapshot('restored-builtin.png');await captureUI('ui-restored-builtin.png');
 const applied=await readFile(path.join(data,'applied.zip'));await stop();await start();p=await api('project');
 check('fixed_builtin_save_apply_restart_usable',p.scene.components[0].props.pet==='builtin:dsh'&&p.pets.dsh.origin==='project'&&p.diagnostics.length===0&&applied.equals(await readFile(path.join(data,'applied.zip'))));
 await snapshot('restarted-fixed-builtin.png');
 check('usb_never_requested',!p.output.requested);check('no_browser_exceptions_or_console_errors',errors.length===0&&consoleErrors.length===0);
 const result={passed:checks.length,checks,browser_errors:errors,console_errors:consoleErrors,usb_disabled:true,temporary_data:true,cleanup:true};
 await writeFile(path.join(out,'integration.json'),JSON.stringify(result,null,2));
 console.log(JSON.stringify(result));
} finally {
 if(ws)ws.close();if(chrome&&chrome.exitCode===null&&chrome.signalCode===null){const done=new Promise(r=>chrome.once('exit',r));chrome.kill('SIGTERM');await done;}
 await stop();await writeFile(path.join(out,'isolated-engine.log'),engineLog.replace(/(#token=|Bearer )[^\s"<>]+/g,'$1[REDACTED]'));await rm(root,{recursive:true,force:true});
}
