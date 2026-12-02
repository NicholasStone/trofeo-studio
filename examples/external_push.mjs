// API v1 minimal client: no retries; receipt means accepted, not USB delivered.
import {readFile,stat} from 'node:fs/promises';
const port=Number(process.env.TROFEO_EXTERNAL_PORT);
if(!Number.isInteger(port)||port<1||port>65535)throw new Error('Set TROFEO_EXTERNAL_PORT');
const file=process.env.TROFEO_TOKEN_FILE;
if((await stat(file)).mode&0o077)throw new Error('Use chmod 600 for the credential file');
const token=(await readFile(file,'utf8')).trim();
const response=await fetch(`http://127.0.0.1:${port}/api/v1/external/values`,{
 method:'PUT',headers:{Authorization:`Bearer ${token}`,'Content-Type':'application/json'},
 body:JSON.stringify({values:{message:{type:'string',value:'原创云帆模拟：Node 已就绪',ttl_ms:30000}}}),signal:AbortSignal.timeout(5000),
});
if(!response.ok)throw new Error(`Push rejected: ${response.status}; Retry-After: ${response.headers.get('retry-after')||'none'}`);
console.log(await response.json());
