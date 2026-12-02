import {createServer} from 'vite';
import {existsSync, readFileSync} from 'node:fs';
import {homedir} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const root=fileURLToPath(new URL('.',import.meta.url));
const dataDir=process.env.TROFEO_STUDIO_DATA || (
 process.platform==='darwin' ? path.join(homedir(),'Library/Application Support/Trofeo Studio') :
 process.platform==='win32' ? path.join(process.env.LOCALAPPDATA || '.', 'Trofeo Studio') :
 path.join(process.env.XDG_DATA_HOME || path.join(homedir(),'.local/share'),'trofeo-studio')
);
const discovery=path.join(dataDir,'instance.json');
if(!existsSync(discovery))throw new Error('请先启动 Trofeo Studio App 或 CLI 引擎；独立数据目录通过 TROFEO_STUDIO_DATA 指定。');
const instance=JSON.parse(readFileSync(discovery,'utf8'));
if(!instance.url)throw new Error('当前引擎为简洁模式，Web 服务已关闭；请先从菜单栏切回 Web Server / Studio，或用 --mode webserver 重启 CLI。');
const backend=new URL(instance.url);
if(backend.protocol!=='http:' || backend.hostname!=='127.0.0.1' || !backend.port)throw new Error('instance.json 必须指向本机 Studio 引擎。');
const health=await fetch(backend.origin+'/api/v1/health');
if(!health.ok)throw new Error('Studio 引擎尚未就绪，请重新启动引擎后运行开发界面。');
const frontend='http://127.0.0.1:5173';
const server=await createServer({
 root,
 configFile:path.join(root,'vite.config.ts'),
 server:{
  host:'127.0.0.1',port:5173,strictPort:true,
  open:process.env.BROWSER==='none' ? false : '/'+backend.hash,
  fs:{allow:[path.resolve(root,'..')]},
  proxy:{'/api':{
   target:backend.origin,changeOrigin:true,ws:true,
   configure(proxy){
    // Only this development page may translate its Origin to the backend's origin.
    const forwardOrigin=(request,incoming)=>{
     if(incoming.headers.origin===frontend)request.setHeader('origin',backend.origin);
    };
    proxy.on('proxyReq',forwardOrigin);
    proxy.on('proxyReqWs',forwardOrigin);
   },
  }},
 },
});
await server.listen();
console.log('开发界面已连接当前 Studio 引擎；Vue/CSS 热更新，USB 输出继续由引擎控制。');
server.printUrls();
server.bindCLIShortcuts({print:true});
