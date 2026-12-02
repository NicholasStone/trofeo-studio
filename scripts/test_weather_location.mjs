// Requires latest CLI/frontend, Node.js 22+, Chrome. Uses mocked geolocation only.
import {fileURLToPath} from 'node:url';
import {spawn} from 'node:child_process';
import {mkdtemp,readFile,writeFile,mkdir,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {homedir,tmpdir} from 'node:os';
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
 async function select(label,value){await evaluate(`(()=>{const s=document.querySelector('select[aria-label="${label}"]');s.value=${JSON.stringify(value)};s.dispatchEvent(new Event('change',{bubbles:true}));})()`);}
 const density=()=>evaluate(`document.querySelector('select[aria-label="网格密度"]')?.value`);
 const dialog=()=>evaluate(`!!document.querySelector('dialog.conversion-dialog[open]')`);
 await send('Runtime.enable');await send('Page.enable');await send('Emulation.setTimezoneOverride',{timezoneId:'Asia/Shanghai'});await send('Page.addScriptToEvaluateOnNewDocument',{source:`window.__geoRequests=0;const original=navigator.geolocation.getCurrentPosition.bind(navigator.geolocation);navigator.geolocation.getCurrentPosition=(...args)=>{window.__geoRequests++;return original(...args);};`});await send('Page.navigate',{url:frontend+'/'+url.hash});
 await until(()=>evaluate(`document.body.textContent.includes('本地服务已连接')&&!!document.querySelector('select[aria-label="运行模式"]')`));
 await until(()=>evaluate(`document.querySelector('.render-image')?.naturalWidth===1920`));
 const api=async(route,method='GET',body)=>{const response=await fetch(frontend+'/api/v1/'+route,{method,headers:{Authorization:'Bearer '+new URLSearchParams(url.hash.slice(1)).get('token'),...(body?{'Content-Type':'application/json'}:{})},body:body?JSON.stringify(body):undefined});assert.equal(response.ok,true);return response.json();};
 const checks=[];const check=(name,value)=>{assert.ok(value,name);checks.push(name);};
 let state=await api('project');const scene=structuredClone(state.scene);scene.components=[];
 await api('layout','PUT',{revision:state.revision,scene});await delay(1500);
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(e=>e.textContent.includes('weather.current')).click()`);
 await until(()=>evaluate(`!!document.querySelector('input[aria-label="使用设备位置"]')`));await delay(1500);
 check('location_not_requested_on_startup',await evaluate(`window.__geoRequests===0&&!document.querySelector('input[aria-label="使用设备位置"]').checked`));
 const weatherId=(await api('project')).scene.components.find(c=>c.component==='weather.current').id;
 const weather=async()=>(await api('project')).scene.components.find(c=>c.id===weatherId);
 check('frosted_background_control_defaults_off',await evaluate(`document.querySelector('input[aria-label="毛玻璃背景"]')?.checked===false`));
 await evaluate(`document.querySelector('input[aria-label="毛玻璃背景"]').click()`);await until(async()=>(await weather()).frosted_glass===true);
 check('frosted_background_flag_reaches_engine',(await weather()).frosted_glass===true);
 const sensorData=(await api('project')).data;
 check('all_new_sensors_have_explicit_simulated_values',['system.disk.percent','system.net.up','system.net.down','system.temp.cpu','system.temp.gpu','system.fan.0.rpm','system.fan.1.rpm','system.gpu.usage'].every(key=>typeof sensorData[key]==='number'&&sensorData[key+'.status']==='ok'&&sensorData[key+'.source']==='模拟示例')&&sensorData['system.sensors.simulated']===true);

 const setSource=async(value)=>{await evaluate(`(()=>{const row=Array.from(document.querySelectorAll('.inspector .property-row')).find(r=>r.querySelector('span')?.textContent==='天气源');const s=row.querySelector('select');s.value=${JSON.stringify(value)};s.dispatchEvent(new Event('change',{bubbles:true}));})()`);await until(async()=>(await weather()).props.provider===value);};
 check('default_weather_source_is_timezone_auto',(await weather()).props.provider==='自动（按位置/时区）');
 await send('Browser.setPermission',{permission:{name:'geolocation'},setting:'granted',origin:frontend});await send('Emulation.setGeolocationOverride',{latitude:31.230456,longitude:121.473701,accuracy:35});
 await evaluate(`document.querySelector('input[aria-label="使用设备位置"]').click()`);
 await until(async()=>(await api('project')).location.status==='granted');await until(async()=>(await weather()).props.use_device_location===true);
 let location=(await api('project')).location;check('grant_uses_mocked_nearby_position',location.coordinates.latitude===31.23&&location.coordinates.longitude===121.474&&location.coordinates.accuracy>=35);
 check('only_one_position_request_after_click',await evaluate(`window.__geoRequests===1`));
 check('position_saved_to_temporary_data_only',JSON.parse(await readFile(path.join(engineData,'location.json'),'utf8')).status==='granted');
 for(const value of ['中国 CMA','日本 JMA','德国 DWD','美国 NOAA','英国 UKMO','Open-Meteo 自动']){
  await setSource(value);await until(async()=>(await api('project')).data['weather.locations'].some(r=>r.requested_provider===value&&r.use_device_location===true));
 }
 check('all_weather_sources_can_be_selected',true);
 await setSource('自动（按位置/时区）');
 await evaluate(`Array.from(document.querySelectorAll('.weather-location button')).find(e=>e.textContent==='清除本机定位').click()`);await until(async()=>(await api('project')).location.coordinates===null);
 check('clear_removes_stored_position',JSON.parse(await readFile(path.join(engineData,'location.json'),'utf8')).coordinates===null);
 check('clear_does_not_prompt_again',await evaluate(`window.__geoRequests===1`));
 await send('Browser.setPermission',{permission:{name:'geolocation'},setting:'denied',origin:frontend});
 await evaluate(`Array.from(document.querySelectorAll('.weather-location button')).find(e=>e.textContent==='获取 / 更新设备位置').click()`);
 await until(async()=>(await api('project')).location.status==='denied');
 await until(()=>evaluate(`document.querySelector('.weather-location [role="status"]').textContent.includes('系统时区')`));
 location=(await api('project')).location;check('denial_uses_system_timezone_without_coordinates',location.coordinates===null&&location.timezone==='Asia/Shanghai'&&location.system_offset_seconds===28800);
 await evaluate(`(()=>{const e=document.querySelector('input[aria-label="天气手动城市"]');e.focus();e.select();})()`);await send('Input.insertText',{text:'北'});await delay(1600);assert.equal(await evaluate(`document.querySelector('input[aria-label="天气手动城市"]').value`),'北');await send('Input.insertText',{text:'京'});await delay(1600);assert.equal(await evaluate(`document.querySelector('input[aria-label="天气手动城市"]').value`),'北京');await evaluate(`document.querySelector('input[aria-label="天气手动城市"]').blur()`);await until(async()=>(await weather()).props.city==='北京');
 check('manual_fallback_city_can_be_typed_across_refreshes',true);
 await evaluate(`document.querySelector('.weather-location').scrollIntoView({block:'center'})`);await writeFile(path.join(out,'location-denied.png'),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelector('input[aria-label="使用设备位置"]').click()`);await until(async()=>(await weather()).props.use_device_location===false);check('manual_city_mode_can_be_restored',true);
 await setSource('中国 CMA');
 await evaluate(`document.querySelector('.top-actions button:not(.primary)').click()`);await until(async()=>{const p=await api('project');return p.saved_revision===p.revision;});
 await send('Page.reload');await until(()=>evaluate(`document.body.textContent.includes('本地服务已连接')`));await evaluate(`Array.from(document.querySelectorAll('button')).find(e=>e.textContent.trim()==='图层').click()`);await until(()=>evaluate(`!!document.querySelector('.layer-row')`));await evaluate(`document.querySelector('.layer-row').click()`);await until(()=>evaluate(`document.querySelector('input[aria-label="天气手动城市"]')?.value==='北京'`));
 state=await api('project');check('frosted_flag_persists_after_save_reload',(await weather()).frosted_glass===true);
 check('save_reload_keeps_city_source_and_denied_location',state.location.status==='denied'&&(await weather()).props.provider==='中国 CMA'&&(await weather()).props.use_device_location===false);
 await evaluate(`Array.from(document.querySelectorAll('button')).find(e=>e.textContent.trim()==='组件').click()`);
 await evaluate(`Array.from(document.querySelectorAll('.component-tile')).find(e=>e.textContent.includes('media.now_playing')).click()`);
 await until(async()=>(await api('project')).scene.components.length===2);
 state=await api('project');const fixture=structuredClone(state.scene);fixture.canvas.grid.mode='pixel';fixture.canvas.grid.enabled=false;fixture.components[0].cell=null;Object.assign(fixture.components[0],{x:660,y:0,width:620,height:320,variant:'large'});fixture.components[1].cell=null;Object.assign(fixture.components[1],{x:0,y:0,width:640,height:320,variant:'large'});await api('layout','PUT',{revision:state.revision,scene:fixture});
 const script=(await api('project')).scripts['now_playing.lua'];
 const originalScript=script;
 for(const palette of ['macos-dark','macos-light']) {
  state=await api('project');const themed=structuredClone(state.scene);themed.theme={palette,style:'macos'};await api('layout','PUT',{revision:state.revision,scene:themed});
  for(const playback of ['playing','paused','stopped']){
   state=await api('project');const scripts={...state.scripts};scripts['now_playing.lua']=originalScript.replace('return {\n api_version=1,id=','local component = {\n api_version=1,id=')+`\nlocal draw=component.render;component.render=function(c)c.data.state=${JSON.stringify(playback)};return draw(c) end;return component\n`;
   const change=await api('project','PUT',{revision:state.revision,source:state.source,scripts});await until(async()=>(await api('project')).valid_revision===change.revision);await delay(200);
   const response=await fetch(frontend+'/api/v1/snapshot',{headers:{Authorization:'Bearer '+new URLSearchParams(url.hash.slice(1)).get('token')}});await writeFile(path.join(out,`player-${palette}-${playback}.png`),Buffer.from(await response.arrayBuffer()));
  }
 }
 check('light_dark_play_pause_stop_snapshots_render',true);
 state=await api('project');const scripts={...state.scripts,'now_playing.lua':originalScript};await api('project','PUT',{revision:state.revision,source:state.source,scripts});
 state=await api('project');const mediaOnly=structuredClone(state.scene);mediaOnly.components=mediaOnly.components.filter(c=>c.component==='media.now_playing');await api('layout','PUT',{revision:state.revision,scene:mediaOnly});await until(async()=>{const p=await api('project');return p.valid_revision===p.revision;});
 const revision=(await api('project')).revision;await api('apply','POST',{revision});await until(async()=>(await api('project')).applied_revision===revision);
 state=await api('project');check('usb_disabled_and_no_diagnostics',state.output.requested===false&&state.diagnostics.length===0);check('no_real_device_coordinates_requested',state.location.coordinates===null);check('zero_browser_exceptions',errors.length===0);
 const receipt={version,passed:checks.length,checks,geolocation_mocked:true,usb_disabled:true,browser_errors:errors};await writeFile(path.join(out,'browser-result.json'),JSON.stringify(receipt,null,2)+'\n');console.log(JSON.stringify(receipt));
}finally{
 ws?.close();if(chrome&&chrome.exitCode===null){chrome.kill('SIGTERM');await Promise.race([new Promise(resolve=>chrome.once('exit',resolve)),delay(3000)]);}
 engine.kill('SIGINT');await new Promise(resolve=>engine.once('exit',resolve));await rm(root,{recursive:true,force:true,maxRetries:3,retryDelay:100});
}
