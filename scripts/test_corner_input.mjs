// Run with Node.js 22+ and Chrome installed: node scripts/test_corner_input.mjs
import {fileURLToPath} from 'node:url';
import {spawn} from 'node:child_process';
import {mkdtemp,readFile,writeFile,mkdir,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
const workspace=fileURLToPath(new URL('../',import.meta.url));
const version=JSON.parse(await readFile(path.join(workspace,'studio-web/package.json'),'utf8')).version;
const root=await mkdtemp(path.join(tmpdir(),'trofeo-dev-live-'));
const out=path.join(workspace,'artifacts/releases',version);await mkdir(out,{recursive:true});
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const engineData=path.join(root,'engine');
const engine=spawn(path.join(workspace,'target/release/trofeo-studio'),['serve','--mode','webserver','--data-dir',engineData,'--demo','--no-usb'],{stdio:'ignore',env:{...process.env,TROFEO_AGENT_HOME:path.join(root,'empty-agents')}});
await until(()=>existsSync(path.join(engineData,'instance.json')));
const info=JSON.parse(await readFile(path.join(engineData,'instance.json'),'utf8'));
const url=new URL(info.url),frontend=url.origin;
let chrome,ws;const errors=[];
async function until(fn){for(let i=0;i<100;i++){if(await fn())return;await delay(100);}throw new Error('UI wait timed out');}
try{
 chrome=spawn(process.env.CHROME_BIN||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',['--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--window-size=1440,1000','--remote-debugging-port=0','--user-data-dir='+path.join(root,'chrome'),'about:blank'],{stdio:'ignore'});
 await until(()=>existsSync(path.join(root,'chrome/DevToolsActivePort')));
 const port=(await readFile(path.join(root,'chrome/DevToolsActivePort'),'utf8')).split('\n')[0];
 const targets=await (await fetch('http://127.0.0.1:'+port+'/json/list')).json();
 ws=new WebSocket(targets.find(t=>t.type==='page').webSocketDebuggerUrl);
 await new Promise(resolve=>ws.addEventListener('open',resolve,{once:true}));
 let id=0;const pending=new Map();
 ws.addEventListener('message',event=>{const m=JSON.parse(event.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(new Error(m.error.message)):p.resolve(m.result);}else if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.exception?.description||m.params.exceptionDetails.text);});
 function send(method,params={}){return new Promise((resolve,reject)=>{const n=++id;pending.set(n,{resolve,reject});ws.send(JSON.stringify({id:n,method,params}));});}
 async function evaluate(expression){const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});assert.ok(!r.exceptionDetails,r.exceptionDetails?.text);return r.result.value;}
 await send('Runtime.enable');await send('Page.enable');await send('Page.navigate',{url:frontend+'/'+url.hash});
 await until(()=>evaluate(`document.body.textContent.includes('本地服务已连接')&&!!document.querySelector('select[aria-label="运行模式"]')`));
 await until(()=>evaluate(`document.querySelector('.render-image')?.naturalWidth===1920`));
 const api=async(route,method='GET',body)=>{const response=await fetch(frontend+'/api/v1/'+route,{method,headers:{Authorization:'Bearer '+new URLSearchParams(url.hash.slice(1)).get('token'),...(body?{'Content-Type':'application/json'}:{})},body:body?JSON.stringify(body):undefined});assert.equal(response.ok,true);return response.json();};
 const checks=[];const check=(name,value)=>{assert.ok(value,name);checks.push(name);};
 let state=await api('project');const scene=structuredClone(state.scene);scene.components=[];
 await api('layout','PUT',{revision:state.revision,scene});await delay(1500);
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(e=>e.textContent.includes('basic.text')).click()`);
 await until(()=>evaluate(`!!document.querySelector('input[aria-label="统一圆角"]')`));
 state=await api('project');const setup=structuredClone(state.scene);setup.canvas.grid.mode='pixel';setup.canvas.grid.enabled=false;
 setup.components[0].cell=null;Object.assign(setup.components[0],{x:40,y:40,width:200,height:100,background:'#123456CC',opacity:0.75,show_border:true});setup.components[0].props.text='';
 await api('layout','PUT',{revision:state.revision,scene:setup});
 await until(()=>evaluate(`document.querySelector('input[aria-label="统一圆角"]').value==='18'`));
 // Native input events deliberately leave focus in the number field across refreshes.
 const current=async()=>(await api('project')).scene.components[0];
 const readValue=label=>evaluate(`document.querySelector('input[aria-label="${label}"]')?.value`);
 const focus=label=>evaluate(`(()=>{const e=document.querySelector('input[aria-label="${label}"]');e.scrollIntoView({block:'center'});e.focus();e.select();})()`);
 const key=async(key,code,virtual)=>{await send('Input.dispatchKeyEvent',{type:'keyDown',key,code,windowsVirtualKeyCode:virtual,nativeVirtualKeyCode:virtual});await send('Input.dispatchKeyEvent',{type:'keyUp',key,code,windowsVirtualKeyCode:virtual,nativeVirtualKeyCode:virtual});};
 const commit=()=>key('Tab','Tab',9);
 await focus('统一圆角');await send('Input.insertText',{text:'4'});await delay(1600);
 check('uniform_first_digit_survives_refresh',await readValue('统一圆角')==='4');
 check('typing_does_not_commit_before_blur',(await current()).corner_radii==null);
 await send('Input.insertText',{text:'7'});await delay(1600);
 check('uniform_slow_multi_digit_input_survives',await readValue('统一圆角')==='47');
 await commit();await until(async()=>(await current()).corner_radii?.every(r=>r===47));
 check('uniform_blur_commits_all_four',true);
 const expected=[47,47,47,47];
 for(const [label,index,lastDigit] of [['左上圆角',0,'2'],['右上圆角',1,'3'],['右下圆角',2,'4'],['左下圆角',3,'5']]){
  await focus(label);await send('Input.insertText',{text:'1'});await delay(1600);assert.equal(await readValue(label),'1',label);
  await send('Input.insertText',{text:lastDigit});await delay(1600);assert.equal(await readValue(label),'1'+lastDigit,label);
  expected[index]=Number('1'+lastDigit);await commit();await until(async()=>JSON.stringify((await current()).corner_radii)===JSON.stringify(expected));
  check(label+'_slow_typing_and_commit',true);
 }
 await focus('左上圆角');await key('Backspace','Backspace',8);await delay(1600);
 check('empty_edit_survives_refresh',await readValue('左上圆角')==='');
 check('empty_edit_keeps_saved_radius',(await current()).corner_radii[0]===12);
 await send('Input.insertText',{text:'26'});await delay(1600);assert.equal(await readValue('左上圆角'),'26');await commit();expected[0]=26;
 await until(async()=>(await current()).corner_radii[0]===26);check('clear_then_retype_commits',true);
 await focus('右上圆角');await key('Backspace','Backspace',8);await delay(1600);assert.equal(await readValue('右上圆角'),'');await commit();await until(async()=>await readValue('右上圆角')==='13');
 check('empty_blur_restores_previous_value',(await current()).corner_radii[1]===13);
 await focus('左上圆角');await key('ArrowUp','ArrowUp',38);await delay(1600);assert.equal(await readValue('左上圆角'),'27');await commit();expected[0]=27;
 await until(async()=>(await current()).corner_radii[0]===27);check('native_number_step_survives_refresh',true);
 await evaluate(`document.querySelector('.corner-settings').scrollIntoView({block:'center'})`);
 await writeFile(path.join(out,'corner-typing.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelector('.top-actions button:not(.primary)').click()`);await until(async()=>{const p=await api('project');return p.saved_revision===p.revision;});
 const revision=(await api('project')).revision;await until(async()=>(await api('project')).valid_revision===revision);await api('apply','POST',{revision});await until(async()=>(await api('project')).applied_revision===revision);
 await send('Page.reload');await until(()=>evaluate(`document.body.textContent.includes('本地服务已连接')`));
 await evaluate(`Array.from(document.querySelectorAll('button')).find(e=>e.textContent.trim()==='图层').click()`);await until(()=>evaluate(`document.querySelectorAll('.layer-row').length===1`));await evaluate(`document.querySelector('.layer-row').click()`);
 await until(async()=>await readValue('左上圆角')==='27');
 check('save_apply_reload_preserves_typed_values',JSON.stringify((await current()).corner_radii)===JSON.stringify(expected));
 state=await api('project');check('usb_disabled_and_no_diagnostics',state.output.requested===false&&state.diagnostics.length===0);check('zero_browser_exceptions',errors.length===0);
 const receipt={version,passed:checks.length,checks,native_keyboard_events:true,usb_disabled:true,browser_errors:errors};await writeFile(path.join(out,'browser-result.json'),JSON.stringify(receipt,null,2)+'\n');console.log(JSON.stringify(receipt));
}finally{
 ws?.close();if(chrome&&chrome.exitCode===null){chrome.kill('SIGTERM');await Promise.race([new Promise(resolve=>chrome.once('exit',resolve)),delay(3000)]);}
 engine.kill('SIGINT');await new Promise(resolve=>engine.once('exit',resolve));await rm(root,{recursive:true,force:true,maxRetries:3,retryDelay:100});
}
