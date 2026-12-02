// Isolated HTTP + Chrome acceptance. Node 22+, macOS hardware access for the accelerated path.
// No USB, no installed App, and all service/Chrome data live in a temporary directory.
import {spawn} from 'node:child_process';
import {mkdtemp,readFile,writeFile,mkdir,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
const workspace=fileURLToPath(new URL('../',import.meta.url));
const binary=path.resolve(process.argv[2]||path.join(workspace,'target/release/trofeo-studio'));
const root=await mkdtemp(path.join(tmpdir(),'trofeo-acceleration-'));
const out=path.join(workspace,'artifacts/v0.12');await mkdir(out,{recursive:true});
const data=path.join(root,'data'),checks=[],errors=[];
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
let engine,chrome,ws,info,base,token;
const check=(name,condition)=>{assert.ok(condition,name);checks.push(name);console.log('PASS',name);};
async function until(fn){for(let i=0;i<150;i++){if(await fn())return;await delay(100);}throw new Error('Acceptance wait timed out');}
async function start(){
 engine=spawn(binary,['serve','--mode','webserver','--data-dir',data,'--no-usb'],{stdio:'ignore',env:{...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agents')}});
 await until(()=>existsSync(path.join(data,'instance.json')));
 info=JSON.parse(await readFile(path.join(data,'instance.json'),'utf8'));const url=new URL(info.url);
 base=url.origin;token=new URLSearchParams(url.hash.slice(1)).get('token');
 await until(async()=>(await api('project')).valid_revision!==null);
}
async function stop(){if(engine&&engine.exitCode===null){const stopped=new Promise(resolve=>engine.once('exit',resolve));engine.kill('SIGINT');await stopped;}}
async function api(route,method='GET',body,expected=200,auth=true){
 const response=await fetch(base+'/api/v1/'+route,{method,headers:{...(auth?{Authorization:'Bearer '+token}:{}),...(body?{'Content-Type':'application/json'}:{})},body:body?JSON.stringify(body):undefined});
 assert.equal(response.status,expected,route+': '+response.status);
 return response.headers.get('content-type')?.includes('application/json')?response.json():response.text();
}
try{
 await start();let initial=await api('project');
 check('default_independent_auto_settings',JSON.stringify(initial.acceleration.settings)===JSON.stringify({encoding:'auto',gpu:'auto'}));
 await api('acceleration','PUT',{encoding:'software',gpu:'off'},401,false);check('preferences_require_auth',true);
 for(const body of [{encoding:'invalid',gpu:'off'},{encoding:'software',gpu:'invalid'},{encoding:'software',gpu:'off',unknown:true}])await api('acceleration','PUT',body,422);
 check('invalid_preferences_rejected',true);
 for(const encoding of ['auto','hardware','software'])for(const gpu of ['auto','on','off']){
  await api('acceleration','PUT',{encoding,gpu});const s=await api('project');assert.deepEqual(s.acceleration.settings,{encoding,gpu});
 }
 check('all_nine_settings_combinations',true);
 let state=await api('project');
 for(const k of ['source','scripts','revision','saved_revision','applied_revision','display','ui'])assert.deepEqual(state[k],initial[k],k);
 check('preferences_preserve_scene_revisions_and_display',true);
 const scene=structuredClone(state.scene),clock=scene.components.find(c=>c.component==='clock.card')||scene.components[0];
 scene.components=[clock];clock.component='clock.card';clock.props={};clock.bindings={time:'clock.time',date:'clock.date',seconds:'clock.seconds'};clock.frosted_glass=true;
 await api('layout','PUT',{revision:state.revision,scene});await until(async()=>{state=await api('project');return state.valid_revision===state.revision;});
 await api('acceleration','PUT',{encoding:'auto',gpu:'on'});
 await until(async()=>{state=await api('project');return state.acceleration.encoding.backend==='videotoolbox'&&state.acceleration.gpu.state==='ok';});
 check('actual_hardware_jpeg_and_gpu_report_normal',true);
 await api('apply','POST',{revision:state.revision});await until(async()=>(await api('project')).applied_revision===state.revision);
 const applied=await readFile(path.join(data,'applied.zip'));
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--window-size=1440,1000','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:'ignore'});
 await until(()=>existsSync(path.join(root,'chrome/DevToolsActivePort')));
 const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];
 const targets=await(await fetch('http://127.0.0.1:'+port+'/json/list')).json();
 ws=new WebSocket(targets.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise(resolve=>ws.addEventListener('open',resolve,{once:true}));
 let id=0;const pending=new Map();
 ws.addEventListener('message',event=>{const m=JSON.parse(event.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(new Error(m.error.message)):p.resolve(m.result);}else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);});
 const send=(method,params={})=>new Promise((resolve,reject)=>{const n=++id;pending.set(n,{resolve,reject});ws.send(JSON.stringify({id:n,method,params}));});
 async function evaluate(expression){const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,r.exceptionDetails?.text);return r.result.value;}
 await send('Runtime.enable');await send('Page.enable');await send('Page.navigate',{url:info.url});
 await until(()=>evaluate(`document.body.textContent.includes('本地服务已连接')&&document.querySelector('.render-image')?.naturalWidth===1920`));
 await evaluate(`Array.from(document.querySelectorAll('button')).find(e=>e.textContent.trim()==='渲染加速').click()`);
 await until(()=>evaluate(`document.querySelector('[aria-label="GPU 加速状态"]')?.dataset.state==='ok'`));
 check('ui_normal_hardware_status_visible',await evaluate(`document.querySelector('[aria-label="JPEG 编码状态"]').textContent.includes('正常')`));
 const select=async(label,value)=>{await evaluate(`(()=>{const e=document.querySelector('select[aria-label="${label}"]');e.value='${value}';e.dispatchEvent(new Event('change',{bubbles:true}));})()`);};
 await select('GPU 加速','off');await until(async()=>(await api('project')).acceleration.settings.gpu==='off');
 await until(()=>evaluate(`document.querySelector('[aria-label="GPU 加速状态"]')?.dataset.state==='unavailable'`));
 check('ui_off_status_and_independent_encoder',(await api('project')).acceleration.settings.encoding==='auto');
 await select('JPEG 编码后端','software');await until(async()=>(await api('project')).acceleration.encoding.backend==='software');
 await select('GPU 加速','on');await until(async()=>(await api('project')).acceleration.gpu.state==='ok');
 check('ui_gpu_with_software_jpeg',(await api('project')).acceleration.settings.encoding==='software');
 // UI response fixtures only: exercise the same three-state API contract without a production fault switch.
 await evaluate(`window.originalFetch=window.fetch;window.fetch=async(...args)=>{const r=await window.originalFetch(...args);if(args[0]==='/api/v1/project'){const body=await r.json();body.acceleration.encoding={state:'degraded',backend:'software',message:'模拟 VideoToolbox 会话创建失败'};body.acceleration.gpu={state:'degraded',backend:'cached_cpu',message:'模拟 GPU 不可用'};return new Response(JSON.stringify(body),{status:r.status,headers:r.headers});}return r;}`);
 await until(()=>evaluate(`document.querySelector('[aria-label="GPU 加速状态"]')?.dataset.state==='degraded'`));
 check('ui_gpu_unavailable_fallback_reason',await evaluate(`document.querySelector('[aria-label="GPU 加速状态"]').textContent.includes('模拟 GPU 不可用')`));
 check('ui_encoder_creation_fallback_reason',await evaluate(`document.querySelector('[aria-label="JPEG 编码状态"]').textContent.includes('降级')&&document.querySelector('[aria-label="JPEG 编码状态"]').textContent.includes('会话创建失败')`));
 await writeFile(path.join(out,'ui-fallback.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`window.fetch=window.originalFetch`);await until(()=>evaluate(`document.querySelector('[aria-label="GPU 加速状态"]')?.dataset.state==='ok'`));
 await writeFile(path.join(out,'ui-acceleration.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelector('[aria-label="关闭渲染加速"]').click()`);
 // Count distinct playback frames: draft and playback share a sequence counter, so use changes, not deltas.
 const pacing=[];
 for(const [demo,fps] of [[true,12],[false,2]]){
  await api('mode','POST',{demo});await delay(750);
  let last=(await api('project')).frame_seq,count=0;const begin=performance.now();
  while(performance.now()-begin<3200){const s=await api('project');if(s.frame_seq!==last){count++;last=s.frame_seq;}await delay(20);}
  const measured=count/((performance.now()-begin)/1000);pacing.push({target_fps:fps,measured_fps:measured});
  check('engine_paces_at_'+fps+'fps',measured>fps*.65&&measured<fps*1.35);
 }
 await stop();await start();await send('Page.navigate',{url:info.url});
 await until(()=>evaluate(`document.body.textContent.includes('本地服务已连接')`));
 check('preferences_persist_across_engine_restart',JSON.stringify((await api('project')).acceleration.settings)===JSON.stringify({encoding:'software',gpu:'on'}));
 check('applied_snapshot_preserved',applied.equals(await readFile(path.join(data,'applied.zip'))));
 state=await api('project');check('usb_disabled_and_no_diagnostics',state.output.requested===false&&state.diagnostics.length===0);
 await api('output','POST',{enabled:true},403);check('usb_cannot_be_enabled',true);
 check('no_browser_exceptions',errors.length===0);
 const receipt={passed:checks.length,checks,pacing,status_display_uses_response_fixtures:true,actual_backend_fallbacks_tested_in:'tests/studio_v012.rs',usb_disabled:true,browser_errors:errors};
 await writeFile(path.join(out,'integration.json'),JSON.stringify(receipt,null,2)+'\n');console.log(JSON.stringify(receipt));
}finally{
 ws?.close();if(chrome&&chrome.exitCode===null){const stopped=new Promise(resolve=>chrome.once('exit',resolve));chrome.kill('SIGTERM');await stopped;}
 await stop();await rm(root,{recursive:true,force:true,maxRetries:3,retryDelay:100});
}
