<script setup lang="ts">
import {ref,computed,onMounted,onBeforeUnmount} from 'vue';
type Kind='number'|'string'|'boolean'|'array';
type Field={type:Kind;element_type?:Kind;unit?:string};
type Row=Field&{key:string};
type Status={declaration:Field;status:string;source:string;value:unknown;last_value:unknown;received_at_ms:number|null;ttl_ms:number|null;update_id:number|null};
type App={app_id:string;name:string;enabled:boolean;revoked:boolean;fields:Record<string,Status>;accepted_at:number|null;update_id:number;consumed_update_id:number};
const props=defineProps<{request:(path:string,method?:string,body?:unknown)=>Promise<any>;canBind:boolean}>();
const emit=defineEmits<{close:[];changed:[];bind:[key:string]}>();
const apps=ref<App[]>([]),id=ref(''),name=ref(''),editing=ref(false),enabled=ref(true),fields=ref<Row[]>([]);
const token=ref(''),error=ref(''),busy=ref(false);
const control=ref({enabled:false,app_id:'',state_field:'',attention_field:''});
const controlStatus=ref({enabled:false,status:'unavailable',state:'idle',source:null as string|null});
const controlApp=computed(()=>apps.value.find(a=>a.app_id===control.value.app_id));
let controlLoaded=false;
let timer:ReturnType<typeof setInterval>;
async function refresh(){const result=await props.request('external/apps');apps.value=result.apps;error.value=result.error||'';const status=await props.request('external/pet-control');controlStatus.value=status;if(!controlLoaded){control.value={enabled:status.enabled,app_id:status.app_id,state_field:status.state_field,attention_field:status.attention_field||''};controlLoaded=true;}}
async function saveControl(){
 if(busy.value)return;busy.value=true;error.value='';
 await props.request('external/pet-control','PUT',{...control.value,attention_field:control.value.attention_field||null})
  .then(async status=>{controlStatus.value=status;emit('changed');})
  .catch(e=>{error.value=e.message;}).finally(()=>{busy.value=false;});
}
function edit(app?:App){token.value='';editing.value=!!app;id.value=app?.app_id||'';name.value=app?.name||'';enabled.value=app?.enabled??true;fields.value=app?Object.entries(app.fields).map(([key,s])=>({key,...s.declaration})):[];}
async function action(action:string,app_id=id.value){
 if(busy.value)return;busy.value=true;token.value='';error.value='';
 const declarations=Object.fromEntries(fields.value.map(f=>[f.key,{type:f.type,...(f.type==='array'?{element_type:f.element_type||'number'}:{}),...(f.type==='number'&&f.unit?{unit:f.unit}:{})}]));
 if((action==='create'||action==='update')&&new Set(fields.value.map(f=>f.key)).size!==fields.value.length){error.value='字段名不能重复';busy.value=false;return;}
 await props.request('external/apps','POST',{action,app_id,...(action==='create'||action==='update'?{name:name.value,fields:declarations,enabled:enabled.value}:{})})
  .then(async result=>{token.value=result.token||'';if(action==='create'||action==='update')editing.value=true;await refresh();emit('changed');})
  .catch(e=>{error.value=e.message;}).finally(()=>{busy.value=false;});
}
const labels:Record<string,string>={ok:'正常',stale:'已过期',unavailable:'不可用'};
const time=(n:number|null)=>n?new Date(n).toLocaleTimeString():'尚未收到';
const preview=(value:unknown)=>JSON.stringify(value)?.slice(0,256)??'—';
function close(){token.value='';emit('close');}
onMounted(()=>{refresh().catch(e=>{error.value=e.message;});timer=setInterval(()=>refresh().catch(e=>{error.value=e.message;}),1000);});
onBeforeUnmount(()=>{clearInterval(timer);token.value='';});
</script>
<template>
 <div class="panel-overlay" @click.self="close">
  <section class="panel-controls external-panel" role="dialog" aria-label="第三方数据">
   <div class="panel-heading"><h2>第三方数据</h2><button aria-label="关闭第三方数据" @click="close">×</button></div>
   <p class="small muted">本机数据推送；接受成功不代表 LCD 或 USB 已发送。推送不保存、应用或切换场景。</p>
   <p v-if="error" class="panel-error" role="alert">{{error}}</p>
   <section aria-label="第三方独占控制设置">
    <h3>第三方独占控制</h3>
    <p class="small muted">开启后，透明宠物和 Agent 状态组件仅响应所选应用的状态。原 Agent 提供方与绑定保留并暂停，退出后恢复；无状态或 TTL 过期时待机。</p>
    <label class="panel-toggle"><input type="checkbox" aria-label="第三方独占控制" v-model="control.enabled" :disabled="busy">启用第三方独占控制</label>
    <div class="panel-fields two-columns">
     <label class="panel-field">获授权应用<select aria-label="独占控制应用" v-model="control.app_id" :disabled="busy" @change="control.state_field='';control.attention_field=''">
      <option value="">选择应用</option><option v-for="app in apps" :key="app.app_id" :value="app.app_id" :disabled="!app.enabled||app.revoked">{{app.name}} · {{app.app_id}}{{app.revoked?'（已撤销）':!app.enabled?'（已禁用）':''}}</option>
     </select></label>
     <label class="panel-field">状态字段（string）<select aria-label="独占状态字段" v-model="control.state_field" :disabled="busy">
      <option value="">选择字段</option><option v-for="(s,key) in controlApp?.fields" v-show="s.declaration.type==='string'" :key="key" :value="key" :disabled="s.declaration.type!=='string'">{{key}}</option>
     </select></label>
     <label class="panel-field">需要关注字段（boolean，可选）<select aria-label="独占关注字段" v-model="control.attention_field" :disabled="busy">
      <option value="">不使用</option><option v-for="(s,key) in controlApp?.fields" v-show="s.declaration.type==='boolean'" :key="key" :value="key" :disabled="s.declaration.type!=='boolean'">{{key}}</option>
     </select></label>
    </div>
    <p class="small muted" aria-label="独占控制当前状态">{{controlStatus.enabled?'独占中':'未启用'}} · {{labels[controlStatus.status]}} · {{controlStatus.state}} · {{controlStatus.source||'未选择应用'}}</p>
    <button :disabled="busy||(control.enabled&&(!control.app_id||!control.state_field))" @click="saveControl">保存独占控制设置</button>
   </section>
   <div class="panel-divider"></div>
   <div class="external-apps">
    <article v-for="app in apps" :key="app.app_id" :data-external-app="app.app_id">
     <div class="panel-heading"><strong>{{app.name}} · {{app.app_id}}</strong><span>{{app.revoked?'已撤销':app.enabled?'已启用':'已禁用'}}</span></div>
     <p class="small muted">接收 {{time(app.accepted_at)}} · update_id {{app.update_id}} · 最近采样 {{app.consumed_update_id}}</p>
     <div class="panel-actions"><button @click="edit(app)">编辑应用</button><button :disabled="busy" @click="action('rotate',app.app_id)">轮换凭证</button><button :disabled="busy||app.revoked" @click="action('revoke',app.app_id)">撤销应用</button></div>
     <div v-for="(s,key) in app.fields" :key="key" class="external-status" :data-external-key="String(key)">
      <strong>{{key}} · {{labels[s.status]}} · {{s.declaration.type}}{{s.declaration.unit?' / '+s.declaration.unit:''}}</strong>
      <small>{{s.source}} · {{time(s.received_at_ms)}} · TTL {{s.ttl_ms??'—'}}ms · #{{s.update_id??'—'}}</small>
      <code>当前 {{preview(s.value)}}</code><small>最后有效值 {{preview(s.last_value)}}</small>
      <button :disabled="!canBind" @click="emit('bind',`external.${app.app_id}.${key}`)">绑定到所选组件</button>
     </div>
    </article>
   </div>
   <div v-if="token" class="external-token" role="status"><strong>凭证仅显示这一次，请保存到权限为 0600 的文件</strong><pre data-external-token>{{token}}</pre><button @click="token=''">我已保存，隐藏凭证</button></div>
   <div class="panel-divider"></div>
   <button @click="edit()">新增应用</button>
   <div class="panel-fields two-columns">
    <label class="panel-field">应用 ID<input aria-label="外部应用 ID" v-model="id" :disabled="editing" placeholder="demo" maxlength="48"></label>
    <label class="panel-field">名称<input aria-label="外部应用名称" v-model="name" maxlength="80"></label>
   </div>
   <label v-if="editing" class="panel-toggle"><input type="checkbox" aria-label="启用外部应用" v-model="enabled">启用应用（撤销后需轮换凭证）</label>
   <p class="small muted">最多 64 字段。更改类型或单位会清除该字段旧值，移除字段立即不可用。</p>
   <div v-for="(field,i) in fields" :key="i" class="external-field">
    <input aria-label="外部字段名" v-model="field.key" placeholder="message" maxlength="64">
    <select aria-label="外部字段类型" v-model="field.type"><option>string</option><option>number</option><option>boolean</option><option>array</option></select>
    <select v-if="field.type==='array'" aria-label="数组元素类型" v-model="field.element_type"><option>number</option><option>string</option><option>boolean</option></select>
    <input v-if="field.type==='number'" aria-label="字段单位" v-model="field.unit" placeholder="单位" maxlength="32">
    <button aria-label="移除字段" @click="fields.splice(i,1)">×</button>
   </div>
   <div class="panel-actions"><button :disabled="fields.length>=64" @click="fields.push({key:'',type:'string'})">添加字段</button><button class="primary" :disabled="busy||!id||!name" @click="action(editing?'update':'create')">{{editing?'保存应用':'创建应用'}}</button></div>
  </section>
 </div>
</template>
<style scoped>
.external-panel{width:min(780px,95vw);max-height:90vh;overflow:auto}.external-apps{display:grid;gap:12px;margin:12px 0}.external-apps article{border:1px solid var(--border);padding:12px;border-radius:8px}.external-status{display:grid;gap:4px;padding:10px 0;border-top:1px solid var(--border)}.external-status small{color:var(--muted)}.external-status code{overflow-wrap:anywhere;white-space:pre-wrap}.external-status button{justify-self:start}.external-field{display:flex;gap:6px;margin:6px 0}.external-field input{min-width:50px;width:100%}.external-token{padding:12px;border:1px solid var(--accent);margin:12px 0}.external-token pre{white-space:pre-wrap;overflow-wrap:anywhere;user-select:text}
</style>
