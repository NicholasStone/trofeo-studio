<script setup lang="ts">
import { ref, computed, onMounted, onBeforeUnmount, nextTick, watchEffect } from "vue";
import ExternalPanel from "./ExternalPanel.vue";
import CanvasEditor from "./CanvasEditor.vue";
import { version as appVersion } from "../package.json";
import CodeEditor from "./CodeEditor.vue";
import {
  variants, componentVariants, componentPreset, componentEditError, footprintPx,
  presets,
  gridStep,
  rotateScene,
  logicalDensities, cellRect, setCellField, logicalGrid,
  gridMetrics,
  gridSpan,
  moveGroup,
  // [0.18.6] 像素模式退役，保留读取兼容，近期删除
  // densities,
  normalize,
  place,
  inferVariant,
  type Variant,
} from "./grid";
import { DEFAULT_BINDING, defaultBindings, petBindings, bindingSource } from "./bindings";
import { minuteToTime, timeToMinute, panelError, displayMode } from "./display";
import zenThemePresets from '../../studio-templates/zen/theme-presets.json';
import { palettes, defaultUi, resolvePalette, themeTokens, type UiSettings } from "./theme";
const devMode = import.meta.env.DEV;
const petImporting = ref(false), petId = ref("dsh");
const petFiles = ["待机呼吸休闲", "工作状态-思考冒泡", "工作状态-忙碌点按", "工作状态-清点归档", "工作状态-原地踱步张望", "工作状态-雀跃庆祝", "工作状态-垂头叹气冒汗"].map(name => name + ".webm");
const assetImages = computed(() => (state.value?.assets || []).filter((name: string) => !name.startsWith("pets/") && /\.(png|jpe?g)$/i.test(name)));
const runtimeBusy = ref(false), runtimeStopped = ref(false);
const discarding = ref(false);
async function setRuntime(mode: string) {
  if (runtimeBusy.value || discarding.value) return;
  runtimeBusy.value = true;
  await queue;
  // Keep code edits in the recovery draft before destroying their editor.
  if (localDirty.value) {
    const result = await api('project', 'PUT', {revision: revision.value, source: source.value, scripts: scripts.value}).catch(fail);
    if (!result) { runtimeBusy.value = false; return; }
    revision.value = result.revision;
    localDirty.value = false;
  }
  const result = await api('runtime', 'POST', {mode}).catch(fail);
  if (result && mode === 'simple') {
    closed = true;
    clearInterval(timer);
    suspendFrames();
    if (image.value) URL.revokeObjectURL(image.value);
    image.value = '';
    runtimeStopped.value = true;
    connected.value = false;
  } else if (result) await poll();
  runtimeBusy.value = false;
}
const onRuntimeMode = (event: Event) => setRuntime((event as CustomEvent<string>).detail);
const systemAppearance=window.matchMedia('(prefers-color-scheme: dark)');
const systemDark=ref(systemAppearance.matches);
const onAppearance=(event:MediaQueryListEvent)=>{systemDark.value=event.matches;};
systemAppearance.addEventListener('change',onAppearance);
onBeforeUnmount(()=>systemAppearance.removeEventListener('change',onAppearance));
const state = ref<any>(null),
  scene = ref<any>(null),
  revision = ref(0),
  source = ref(""),
  scripts = ref<Record<string, string>>({});
const sceneBusy=ref(false), rulesOpen=ref(false);
const rulesDraft=ref<any[]>([]), dwellDraft=ref(5);
const playbackSource:Record<string,string>={default:'默认',manual:'手动',automatic:'自动',temporary:'临时'};
const sceneName=(id:string)=>state.value?.applied_scenes?.find((e:any)=>e.id===id)?.name || id || '尚未应用';
async function sceneAction(action:string,id='',extra:Record<string,unknown>={}) {
  if(sceneBusy.value)return;
  sceneBusy.value=true;
  await flushCode().then(async()=>{
    await api('scenes','POST',{revision:revision.value,action,id,...extra});
    hydrate(await api('project'));
    if(live.value)toggleLive();
    selected.value=null;selection.value=[];
  }).catch(fail).finally(()=>{sceneBusy.value=false;});
}
function moveScene(id:string,delta:number) {
  const order:string[]=state.value.scenes.scenes.map((s:any)=>s.id);
  const i=order.indexOf(id),j=i+delta;if(j<0||j>=order.length)return;
  [order[i],order[j]]=[order[j],order[i]];
  sceneAction('reorder','',{order});
}
async function playScene(id?:string) {
  await api('playback','POST',{scene:id??null,hold:id!==undefined}).then(poll).catch(fail);
}
function openRules() {
  rulesDraft.value=clone(state.value.scenes.rules);
  dwellDraft.value=state.value.scenes.minimum_dwell_seconds;rulesOpen.value=true;
}
function newRule() {
  if(!state.value.applied_scenes.length){toast('请先应用项目');return;}
  rulesDraft.value.push({id:'rule-'+Date.now().toString(36),enabled:true,target:state.value.applied_scenes[0].id,priority:0,trigger:{kind:'time',start_minute:480,end_minute:1380},temporary_seconds:null});
}
function ruleKind(rule:any,kind:string) {
  rule.trigger=kind==='time'?{kind,start_minute:480,end_minute:1380}:kind==='media'?{kind,state:'playing'}:{kind,provider:'codex',state:'busy'};rule.temporary_seconds=null;
}
async function saveRules() {
  await flushCode().then(async()=>{
    await api('rules','PUT',{revision:revision.value,rules:rulesDraft.value,minimum_dwell_seconds:dwellDraft.value});
    hydrate(await api('project'));rulesOpen.value=false;toast('规则已写入草稿，应用项目后生效');
  }).catch(fail);
}
const selected = ref<string | null>(null),
  leftTab = ref("components"),
  rightTab = ref("design"),
  codeTab = ref("toml"),
  codeOpen = ref(false),
  scriptFile = ref("cpu.lua");
const selection = ref<string[]>([]);
const sourceCatalog = ref<any[]>([]);
const externalOpen=ref(false);
const controlBindingsLocked=computed(()=>state.value?.pet_control?.enabled===true&&['pet.dsh','agent.card'].includes(current.value?.component));
async function refreshSources(){sourceCatalog.value=await api('sources');}
async function bindExternal(key:string){
 if(controlBindingsLocked.value){toast('第三方独占控制期间，组件原绑定暂停');return;}
 await refreshSources();
 const source=sourceCatalog.value.find(s=>s.key===key);
 const input=Object.entries(meta.value?.inputs||{}).find(([,v]:any)=>v.type===source?.type&&(!v.unit||v.unit===source.unit));
 if(!current.value||!input){toast('请选择有兼容输入的组件');return;}
 binding(input[0],key);externalOpen.value=false;
}

const uiSettings=computed<UiSettings>(()=>state.value?.ui||defaultUi);
const projectPalette = computed(() => palettes.find(p => p.id === scene.value?.theme?.palette));
watchEffect(()=>{
 const p=resolvePalette(uiSettings.value,systemDark.value);
 for(const [key,value] of Object.entries(themeTokens(p))) document.documentElement.style.setProperty(key,value);
 document.documentElement.style.colorScheme=p.appearance;
});
async function setUi(key:keyof UiSettings,value:string){
 const settings={...uiSettings.value,[key]:value};
 const result=await api('ui','PUT',settings).catch(fail);
 if(result)state.value.ui=result;
}
function setProjectTheme(palette:string,style=scene.value?.theme?.style||'macos'){
 change(()=>{scene.value.theme=palette?{palette,style}:null;});
}
const panelOpen = ref(false),
  panelBusy = ref(false);
const panelDraft = ref({
  screen_off: false,
  brightness: 100,
  schedule: {
    enabled: true,
    start_minute: 1380,
    end_minute: 480,
    brightness: 25,
  },
  off_schedule: { enabled: false, start_minute: 1380, end_minute: 480 },
  refresh_fps: null as number | null,
  adaptive_refresh: true,
});
const panelValidation = computed(() => panelError(panelDraft.value));
const accelerationOpen = ref(false), accelerationBusy = ref(false);
const healthLabels: Record<string, string> = {ok: '正常', degraded: '降级', unavailable: '不可用'};
async function setAcceleration(key: 'encoding' | 'gpu', value: string) {
  accelerationBusy.value = true;
  await api('acceleration', 'PUT', {...state.value.acceleration.settings, [key]: value})
    .then(poll).catch(fail);
  accelerationBusy.value = false;
}
const hookOpen = ref(false), hookBusy = ref(false), hookProvider = ref("codex"), hookConfig = ref<any>(null);
const hookInstallResult = ref<any>(null), hookInstallError = ref(""), hookInstalling = ref(false);
async function loadHookConfig() {
  hookBusy.value = true;
  hookConfig.value = null;
  hookInstallResult.value = null;
  hookInstallError.value = "";
  try { hookConfig.value = await api(`agents/hooks?provider=${hookProvider.value}`); }
  catch (e) { fail(e); }
  finally { hookBusy.value = false; }
}
async function openHookSetup() { await loadHookConfig(); if(hookConfig.value) hookOpen.value = true; }
async function autoInstallHook() {
  if (hookBusy.value) return;
  hookBusy.value = true; hookInstalling.value = true; hookInstallResult.value = null; hookInstallError.value = "";
  await api("agents/hooks", "POST", {provider: hookProvider.value})
    .then(async result => { hookInstallResult.value = result; await poll(); })
    .catch(error => { hookInstallError.value = error.message; })
    .finally(() => { hookBusy.value = false; hookInstalling.value = false; });
}
async function copyHookConfig() {
  try { await navigator.clipboard.writeText(JSON.stringify(hookConfig.value.config, null, 2)); toast("Hook 配置已复制"); }
  catch (e) { fail(e); }
}
function downloadHookConfig() {
  const blob = new Blob([JSON.stringify(hookConfig.value.config, null, 2) + "\n"], {type:"application/json"});
  const url = URL.createObjectURL(blob), link = document.createElement("a");
  link.href=url;link.download=`trofeo-${hookProvider.value}-hooks.json`;link.click();setTimeout(()=>URL.revokeObjectURL(url),1000);
}
async function openPanelControls() {
  if (panelBusy.value || panelOpen.value) return;
  panelBusy.value = true;
  try {
    const display = (await api("project")).display;
    state.value.display = display;
    panelDraft.value = {
      screen_off: display.screen_off ?? false,
      brightness: display.brightness ?? 100,
      schedule: {
        enabled: display.schedule?.enabled ?? true,
        start_minute: display.schedule?.start_minute ?? 1380,
        end_minute: display.schedule?.end_minute ?? 480,
        brightness: display.schedule?.brightness ?? 25,
      },
      off_schedule: {
        enabled: display.off_schedule?.enabled ?? false,
        start_minute: display.off_schedule?.start_minute ?? 1380,
        end_minute: display.off_schedule?.end_minute ?? 480,
      },
      refresh_fps: display.refresh_fps ?? null,
      adaptive_refresh: display.adaptive_refresh ?? true,
    };
    panelOpen.value = true;
  } catch (e) {
    fail(e);
  } finally {
    panelBusy.value = false;
  }
}
async function applyPanelControls() {
  if (panelValidation.value || panelBusy.value) return;
  panelBusy.value = true;
  try {
    const value = panelDraft.value;
    const body: any = {
      brightness: value.brightness,
      schedule: value.schedule,
      off_schedule: value.off_schedule,
      refresh_fps: value.refresh_fps,
      adaptive_refresh: value.adaptive_refresh,
    };
    if (value.screen_off !== state.value.display.screen_off)
      body.screen_off = value.screen_off;
    await api("display", "POST", body);
    await poll();
    panelOpen.value = false;
    toast("面板设置已保存并生效");
  } catch (e) {
    fail(e);
  } finally {
    panelBusy.value = false;
  }
}
const error = ref(""),
  notice = ref(""),
  busy = ref(0),
  localDirty = ref(false),
  connected = ref(false),
  image = ref(""),
  live = ref(false),
  grid = ref(true),
  gridSettingsOpen = ref(false),
  gridDraft = ref({ mode: "logical", enabled: true, columns: 48, rows: 12, size: 20, gap: 8, fit: true }),
  // [0.18.6] 像素模式退役，保留读取兼容，近期删除
  // gridConversion = ref<any>(null),
  // gridChanges = ref<any[]>([]),
  addVariant = ref<Variant>("normal"),
  zoom = ref<number | null>(null),
  workspace = ref<HTMLElement>(),
  available = ref(800);
let queue = Promise.resolve(),
  pendingLayout: any = null,
  pumping = false,
  timer: ReturnType<typeof setInterval> | undefined,
  ws: WebSocket | undefined,
  reconnect: ReturnType<typeof setTimeout> | undefined,
  closed = false;
let history: any[] = [];
let historyIndex = -1;
const clone = (x: any) => JSON.parse(JSON.stringify(x));
const current = computed(() =>
  scene.value?.components.find((c: any) => c.id === selected.value),
);
const meta = computed(() => {
  const descriptor = state.value?.components?.[current.value?.component];
  if (current.value?.component !== "pet.dsh" || !descriptor) return descriptor;
  return petBindings(descriptor, current.value.props);
});
const currentFootprint = computed(() => footprintPx(meta.value,current.value?.variant,scene.value));
type MediaPlayer = {id: string; name: string; built_in: boolean; seen: boolean; allowed: boolean};
const playerBusy = ref(false), playerToAdd = ref("");
const mediaPlayers = computed<MediaPlayer[]>(() => state.value?.media_players?.sources ?? []);
const builtinPlayers = computed(() => mediaPlayers.value.filter(p => p.built_in));
const extraPlayers = computed(() => mediaPlayers.value.filter(p => !p.built_in && p.allowed));
const playerHistory = computed(() => mediaPlayers.value.filter(p => !p.built_in && !p.allowed));
async function setPlayerAllowed(id: string, allowed: boolean) {
  if (playerBusy.value) return;
  playerBusy.value = true;
  const selected = new Set<string>(state.value.media_players.allowed);
  allowed ? selected.add(id) : selected.delete(id);
  await api("media/players", "PUT", {allowed: [...selected]})
    .then(result => { state.value.media_players = result; playerToAdd.value = ""; })
    .catch(fail).finally(() => { playerBusy.value = false; });
}
const locationBusy = ref(false), locationPending = ref<string | null>(null), locationError = ref("");
const weatherCity = computed<string>({get: () => current.value?.props.city ?? meta.value?.properties.city?.default ?? "上海", set: value => prop("city", value)});
const weatherLocationMessage = computed(() => {
  const location = state.value?.location;
  if (locationPending.value === current.value?.id || location?.request_pending) return "正在请求位置并解析城市、区县…";
  if (!current.value?.props.use_device_location) return "当前使用手动城市，可选择使用设备所在城市、区县的天气。";
  if (location?.coordinates) return `${location.place_name || '正在解析行政区名称'}${location.native_enabled ? ' · 后台每小时更新' : ' · 最近一次定位'}`;
  const reason = location?.status === "denied" ? "定位未获授权" : "未获取到设备位置";
  return `${reason}，自动天气源按系统时区选择；天气城市仍为 ${current.value?.props.city || '上海'}，可手动修改。`;
});
async function requestWeatherLocation() {
  if (locationBusy.value || state.value?.location?.request_pending) return;
  if (live.value || localDirty.value) { toast("请先返回草稿并验证源码"); return; }
  const id = current.value.id;
  locationBusy.value = true; locationPending.value = id; locationError.value = "";
  const request = state.value?.location?.native_available
    ? api('location/request','POST')
    : new Promise<{status: 'granted' | 'denied' | 'unavailable'; coordinates: {latitude: number; longitude: number; accuracy: number} | null}>(resolve => {
      if (!navigator.geolocation) { resolve({status:'unavailable', coordinates:null}); return; }
      navigator.geolocation.getCurrentPosition(position => resolve({status:'granted', coordinates:{latitude:position.coords.latitude,longitude:position.coords.longitude,accuracy:position.coords.accuracy}}), error => resolve({status:error.code===1?'denied':'unavailable',coordinates:null}), {enableHighAccuracy:true,timeout:10000,maximumAge:300000});
    }).then(result => api('location','PUT',{...result,timezone:Intl.DateTimeFormat().resolvedOptions().timeZone}));
  await request.then(result => {
      state.value.location = result;
      change(() => { const component = scene.value.components.find((c:any) => c.id === id); if (component) component.props.use_device_location = true; });
    }).catch(error => { locationError.value = error.message; })
    .finally(() => { locationBusy.value = false; locationPending.value = null; });
}
async function clearDeviceLocation() {
  if (locationBusy.value) return;
  locationBusy.value = true; locationError.value = "";
  await api('location','PUT',{status:'idle',coordinates:null,timezone:Intl.DateTimeFormat().resolvedOptions().timeZone})
    .then(result => { state.value.location = result; })
    .catch(error => { locationError.value = error.message; })
    .finally(() => { locationBusy.value = false; });
}
const cornerRadii = computed<number[]>(() => current.value?.corner_radii ?? Array(4).fill(scene.value?.theme?.style === 'macos' ? Math.min((current.value?.height ?? 0) * .18, 24) : 0));
const unifiedCornerRadius = computed<number | string>({
  get: () => cornerRadii.value.every(r => r === cornerRadii.value[0]) ? cornerRadii.value[0] : "",
  set: value => setCornerRadius(null, String(value)),
});
const cornerInputs = [0, 1, 2, 3].map(index => computed<number | string>({
  get: () => cornerRadii.value[index],
  set: value => setCornerRadius(index, String(value)),
}));
function setCornerRadius(index: number | null, raw: string) {
  const value = Number(raw);
  if (raw.trim() === "" || !Number.isFinite(value)) return;
  const radii = [...cornerRadii.value], radius = Math.max(0, Math.min(4096, value));
  if (index === null) radii.fill(radius); else radii[index] = radius;
  field("corner_radii", radii);
}
const agentAdvanced = ref(false);
const agentProvider = computed(() => current.value?.props.provider ?? meta.value?.properties.provider?.default ?? "自动");
const agentOptions = computed(() => (meta.value?.properties.provider?.options ?? []).filter((name: string) => name !== "按数据绑定" || agentProvider.value === name));
type AgentSnapshot = { provider: string; name: string; state: string; updated_at: number; hook_status?: string; hook_message?: string };
const selectedAgent = computed(() => {
  const agents = (state.value?.data["agents.snapshots"] ?? []) as AgentSnapshot[];
  const ranks: Record<string, number> = {waiting_approval:6, waiting_input:5, reviewing:4, error:3, running:3, thinking:3, completed:2, interrupted:2, idle:1};
  return agents.filter(a => agentProvider.value === "自动" || a.name === agentProvider.value)
    .reduce<AgentSnapshot | undefined>((best, agent) => !best || (ranks[agent.state] ?? 0) > (ranks[best.state] ?? 0)
      || ((ranks[agent.state] ?? 0) === (ranks[best.state] ?? 0) && agent.updated_at > best.updated_at) ? agent : best, undefined);
});
function selectAgent(provider: string) {
  if(controlBindingsLocked.value)return;
  change(() => {
    current.value.props.provider = provider;
    current.value.bindings = defaultBindings(meta.value);
    if (["AGENT", "KIMI", "CODEX", "CLAUDE CODE", "CURSOR", "DSH"].includes(String(current.value.props.title ?? "").toUpperCase())) current.value.props.title = "AGENT";
  });
  agentAdvanced.value = false;
}

const scale = computed(
  () =>
    zoom.value ??
    Math.max(
      0.15,
      Math.min(
        1,
        (available.value - 100) / (scene.value?.canvas.width || 1920),
      ),
    ),
);
const statusText = computed(() =>
  localDirty.value
    ? "源码待验证"
    : revision.value !== state.value?.saved_revision
      ? "草稿未保存"
      : revision.value !== state.value?.applied_revision
        ? "已保存 · 未应用"
        : "与屏幕版本一致",
);
const canApply = computed(
  () =>
    !busy.value &&
    !localDirty.value &&
    state.value?.valid_revision === revision.value,
);
const code = computed({
  get: () =>
    codeTab.value === "lua"
      ? scripts.value[scriptFile.value] || ""
      : source.value,
  set: (v) => {
    if (codeTab.value === "lua") scripts.value[scriptFile.value] = v;
    else source.value = v;
    localDirty.value = true;
  },
});
const metas = computed<any[]>(() =>
  Object.values(state.value?.components || {}),
);
async function api(path: string, method = "GET", body?: any, raw = false) {
  const r = await fetch("/api/v1/" + path, {
    method,
    headers:
      body !== undefined && !raw
        ? { "content-type": "application/json" }
        : undefined,
    body: body === undefined ? undefined : raw ? body : JSON.stringify(body),
  });
  if (!r.ok) {
    const text = await r.text();
    let msg = text;
    try {
      msg = JSON.parse(text).error || text;
    } catch {}
    throw new Error(msg);
  }
  return r.json();
}
function fail(e: any) {
  error.value = e.message || String(e);
}
function toast(s: string) {
  notice.value = s;
  setTimeout(() => {
    if (notice.value === s) notice.value = "";
  }, 3500);
}
function hydrate(s: any, reset = true) {
  state.value = s;
  scene.value = s.scene;
  revision.value = s.revision;
  source.value = s.source;
  scripts.value = { ...s.scripts };
  localDirty.value = false;
  if (reset) {
    history = [clone(s.scene)];
    historyIndex = 0;
  }
  selection.value = selection.value.filter((id) =>
    s.scene?.components.some((c: any) => c.id === id),
  );
  if (!s.scene?.components.some((c: any) => c.id === selected.value))
    selected.value = null;
}
async function poll() {
  try {
    const s = await api("project");
    state.value = s;
    connected.value = true;
    if (!busy.value && !localDirty.value && s.revision !== revision.value)
      hydrate(s);
  } catch (e) {
    connected.value = false;
  }
}
function remember() {
  history = history.slice(0, historyIndex + 1);
  history.push(clone(scene.value));
  if (history.length > 80) history.shift();
  historyIndex = history.length - 1;
}
function submitLayout(snapshot: any) {
  pendingLayout = snapshot;
  if (pumping) return queue;
  pumping = true;
  busy.value++;
  queue = queue
    .then(async () => {
      while (pendingLayout) {
        const next = pendingLayout;
        pendingLayout = null;
        const r = await api("layout", "PUT", {
          revision: revision.value,
          scene: next,
        });
        revision.value = r.revision;
        source.value = r.source;
        if (r.library_script) scripts.value[r.library_script.file] = r.library_script.source;
      }
    })
    .catch((e) => {
      pendingLayout = null;
      fail(e);
    })
    .finally(() => {
      pumping = false;
      busy.value--;
    });
  return queue;
}
function change(fn: () => void, record = true) {
  if (live.value || localDirty.value) {
    toast("请先返回草稿并验证源码");
    return;
  }
  const before=clone(scene.value);
  fn();
  for (const c of scene.value.components) normalize(c, scene.value);
  const sizeError=componentEditError(before,scene.value,state.value.components);
  if(sizeError) {scene.value=before;toast(sizeError);return;}
  if (record) remember();
  submitLayout(clone(scene.value));
}
function transform(id: string, v: any) {
  batchTransform([{ id, ...v }]);
}

function selectCanvas(id: string | null, additive = false) {
  if (!id) {
    selection.value = [];
    selected.value = null;
    return;
  }
  selection.value = additive
    ? selection.value.includes(id)
      ? selection.value.filter((v) => v !== id)
      : [...selection.value, id]
    : [id];
  selected.value = selection.value.at(-1) || null;
}
function batchTransform(values: any[]) {
  change(() => {
    for (const v of values) {
      const c = scene.value.components.find((c: any) => c.id === v.id);
      if (c && !c.locked) {
        Object.assign(c, v);
        normalize(c, scene.value);
        if ((v.width !== undefined || v.height !== undefined) &&
            footprintPx(state.value.components[c.component],c.variant,scene.value)===null)
          c.variant = inferVariant(c.width, c.height, scene.value);
      }
    }
  });
}
function align(kind: string) {
  const items = scene.value.components.filter(
    (c: any) => selection.value.includes(c.id) && !c.locked,
  );
  if (items.length < 2) return;
  change(() => {
    if (kind === "left") {
      const x = Math.min(...items.map((c: any) => c.x));
      for (const c of items) c.x = x;
    }
    if (kind === "top") {
      const y = Math.min(...items.map((c: any) => c.y));
      for (const c of items) c.y = y;
    }
    if (kind === "distribute" && items.length > 2) {
      items.sort((a: any, b: any) => a.x - b.x);
      const span = items.at(-1).x + items.at(-1).width - items[0].x;
      const gap =
        (span - items.reduce((n: number, c: any) => n + c.width, 0)) /
        (items.length - 1);
      let x = items[0].x;
      for (const c of items) {
        c.x = Math.round(x);
        x += c.width + gap;
      }
    }
  });
}
function field(key: string, value: any) {
  if (current.value)
    change(() => {
      current.value[key] = value;
      if (["width", "height"].includes(key) && !currentFootprint.value) {
        normalize(current.value, scene.value);
        current.value.variant = inferVariant(
          current.value.width,
          current.value.height,
          scene.value,
        );
      }
    });
}
function prop(key: string, value: any) {
  if(controlBindingsLocked.value&&['provider','react_to_agents'].includes(key))return;
  if (current.value) change(() => {
    current.value!.props[key] = value;
    // These three providers have no OpenUsage/native adapter. A source change
    // must select a valid provider rather than leave a hidden invalid choice.
    if (current.value!.component === 'usage.subscription' && key === 'source' && value !== 'CodexBar' &&
      ['kimi','opencodego','deepseek'].includes(current.value!.props.provider)) current.value!.props.provider = 'codex';
  });
}
function binding(key: string, value: string) {
  if(controlBindingsLocked.value)return;
  if (current.value)
    change(() => {
      if (value) current.value.bindings[key] = value;
      else delete current.value.bindings[key];
    });
}
function restoreBindings() {
  if(controlBindingsLocked.value)return;
  if (current.value)
    change(() =>
      Object.assign(current.value.bindings, defaultBindings(meta.value)),
    );
}
function bindingValue(key: string, input: any) {
  if(controlBindingsLocked.value)return `第三方独占 · ${state.value.pet_control.source||'等待数据'} · ${state.value.pet_control.state}（原绑定暂停）`;
  const path = bindingSource(current.value?.bindings[key], input);
  if(path.startsWith("external.")) {
    const status=state.value?.data[path+".status"]||"unavailable";
    return `${({ok:"正常",stale:"已过期",unavailable:"不可用"} as Record<string,string>)[status]||status} · ${path} · ${JSON.stringify(state.value?.data[path]??null).slice(0,80)}`;
  }
  if (input.type === "image")
    return state.value?.data[path] ? "封面已读取" : "暂无封面";
  return !path
    ? "组件将收到不可用状态"
    : state.value?.data[path] == null
      ? "等待数据"
      : JSON.stringify(state.value.data[path]).slice(0, 80);
}
function add(m: any) {
  if (!scene.value) return;
  const id = "widget-" + Date.now().toString(36);
  change(() => {
    scene.value.components.push(
      place(
        componentPreset(m,addVariant.value,{
          id,
          component: m.id,
          x: 40,
          y: 40,
          opacity: 1,
          visible: true,
          locked: false,
          props: Object.fromEntries(
            Object.entries(m.properties).map(([k, p]: any) => [k, p.default]),
          ),
          bindings: defaultBindings(m),
        },scene.value),
        scene.value,
      ),
    );
    selected.value = id;
    selection.value = [id];
  });
}
function remove() {
  if (!current.value) return;
  const ids = selection.value.length ? selection.value : [selected.value!];
  change(() => {
    scene.value.components = scene.value.components.filter(
      (c: any) => !ids.includes(c.id),
    );
    selected.value = null;
    selection.value = [];
  });
}
function duplicate() {
  if (!current.value) return;
  const c = clone(current.value);
  change(() => {
    c.id = "widget-" + Date.now().toString(36);
    c.x += gridStep(scene.value);
    c.y += gridStep(scene.value, "y");
    scene.value.components.push(c);
    selected.value = c.id;
    selection.value = [c.id];
  });
}
function reorder(id: string, dir: number) {
  change(() => {
    const a = scene.value.components;
    const i = a.findIndex((c: any) => c.id === id);
    const j = i + dir;
    if (j >= 0 && j < a.length) [a[i], a[j]] = [a[j], a[i]];
  });
}
function setVariant(v: Variant) {
  if (!current.value || current.value.locked) return;
  change(() =>
    Object.assign(current.value, componentPreset(meta.value,v,current.value,scene.value)),
  );
}
function previewLogical(columns:number,rows:number,gap=scene.value.canvas.grid.gap ?? 8){
 if(live.value || localDirty.value) {toast("请先返回草稿并验证源码");return;}
 const next=logicalGrid(scene.value,columns,rows);
 next.canvas.grid.gap=gap;
 // Rebuild from the original rectangles: free content snaps once, designed
 // content takes its footprint at the target density in both preview and apply.
 next.components=clone(scene.value.components).map((c:any)=>{
   const m=state.value.components[c.component],v=c.variant || inferVariant(c.width,c.height,scene.value);
   return footprintPx(m,v,next) ? componentPreset(m,v,c,next) : normalize(c,next);
 });
 // [0.18.6] 像素模式退役，保留读取兼容，近期删除
 // gridChanges.value=next.components.map((c:any,i:number)=>({id:c.id,before:scene.value.components[i],after:c})).filter((r:any)=>["x","y","width","height"].some(k=>r.before[k]!==r.after[k]));
 // gridConversion.value=next;
 gridDraft.value={...next.canvas.grid};
 return next;
}
// [0.18.6] 像素模式退役，保留读取兼容，近期删除
// function acceptLogical(){
//  change(()=>{scene.value=gridConversion.value;});
//  gridConversion.value=null;
//  gridSettingsOpen.value=false;
//  toast("换算已确认；进阶模式转逻辑模式前已自动备份，保存项目请点击保存");
// }
function geometryMinimum(key:string) {
 const minimum=meta.value?.minimum_size?.[key] || 8;
 if(scene.value.canvas.grid.mode!=='logical')return minimum;
 const m=gridMetrics(scene.value);
 return Math.max(1,Math.ceil((minimum+m.gap)/(key==='width'?m.stepX:m.stepY)));
}
function geometryValue(key:string){
 if(scene.value.canvas.grid.mode!=="logical")return current.value[key];
 const r=cellRect(current.value,scene.value);
 return r[({x:"col",y:"row",width:"columns",height:"rows"} as const)[key as "x"|"y"|"width"|"height"]];
}
function geometryField(key:string,value:number){
 if(!Number.isFinite(value))return;
 if(scene.value.canvas.grid.mode==="logical")change(()=>{setCellField(current.value,key,value,scene.value);});
 else field(key,value);
}
// [0.18.6] 像素模式退役，保留读取兼容，近期删除
// const gridMax = computed(() =>
//   Math.min(
//     256,
//     scene.value?.canvas.width || 256,
//     scene.value?.canvas.height || 256,
//   ),
// );
const gridDensity = computed(() => {
  const g=scene.value?.canvas.grid;
  const columns=Math.max(g?.columns||0,g?.rows||0);
  return g?.mode==="logical" && logicalDensities.some(d=>d.columns===columns) ? `logical-${columns}` : "";
});
const gridPreview = computed(() => gridMetrics({canvas:{...scene.value?.canvas,grid:gridDraft.value}}));
function openGridSettings() {
  const g=scene.value.canvas.grid,rotated=(scene.value.canvas.rotation||0)%180!==0;
  gridDraft.value={...g,mode:"logical",enabled:true,columns:g.mode==="logical"?g.columns:rotated?12:48,rows:g.mode==="logical"?g.rows:rotated?48:12};
  gridSettingsOpen.value = true;
}
// [0.18.6] 像素模式退役，保留读取兼容，近期删除
// function setGrid(
//   size: number,
//   gap = scene.value?.canvas.grid?.gap || 0,
//   fit = !!scene.value?.canvas.grid?.fit,
// ) {
//   if (
//     !Number.isInteger(size) ||
//     size < 8 ||
//     size > gridMax.value ||
//     !Number.isInteger(gap) ||
//     gap < 0 ||
//     gap > 64
//   ) {
//     toast(`格子边长需为 8–${gridMax.value}px，格间距需为 0–64px 的整数`);
//     return false;
//   }
//   if (live.value || localDirty.value) {
//     toast("请先返回草稿并验证源码");
//     return false;
//   }
//   change(() => {
//     scene.value.canvas.grid = { mode:"pixel",columns:24,rows:6,enabled: true, size, gap, fit };
//   });
//   return true;
// }
function pickDensity(value: string) {
  if(value.startsWith("logical-")){
    const d=logicalDensities.find(d=>d.columns===Number(value.slice(8)))!;
    const next=previewLogical(d.columns,d.rows);
    if(next)change(()=>{scene.value=next;});
  }
  // [0.18.6] 像素模式退役，保留读取兼容，近期删除
  // else if (value === "custom") openGridSettings();
  // else if (setGrid(Number(value))) {
  //   gridDraft.value = { ...scene.value.canvas.grid };
  // }
}
function applyGridSettings() {
  const gap=Number(gridDraft.value.gap);
  if(!Number.isInteger(gap)||gap<0||gap>64){toast("格间距需为 0–64px 的整数");return;}
  const rotated=(scene.value.canvas.rotation||0)%180!==0;
  const {columns,rows}=gridDraft.value;
  const next=previewLogical(rotated?rows:columns,rotated?columns:rows,gap);
  if(next){change(()=>{scene.value=next;});gridSettingsOpen.value=false;}
}
function presetRect(v: Variant, m?: any) {
  return scene.value ? componentPreset(m,v,{x:0,y:0},scene.value) : presets[v];
}

const backgroundColor = computed(
  () =>
    current.value?.background ?? meta.value?.default_background ??
    palettes.find(p => p.id === scene.value?.theme?.palette)?.card ?? "#00000000",
);
const backgroundTransparency = computed(() => {
  const alpha = backgroundColor.value.length === 9
    ? parseInt(backgroundColor.value.slice(7), 16) : 255;
  return Math.round((1 - alpha / 255) * 100);
});
function setBackgroundTransparency(percent: number) {
  if (!Number.isFinite(percent)) return;
  const alpha = Math.round((1 - Math.max(0, Math.min(100, percent)) / 100) * 255);
  field("background", backgroundColor.value.slice(0, 7) + alpha.toString(16).padStart(2, "0"));
}
function stack(edge: "front" | "back") {
  if (!current.value) return;
  change(() => {
    const a = scene.value.components,
      i = a.findIndex((c: any) => c.id === selected.value);
    const [c] = a.splice(i, 1);
    if (edge === "front") a.push(c);
    else a.unshift(c);
  });
}
function undo(dir: number) {
  if (localDirty.value || live.value) return;
  const i = historyIndex + dir;
  if (i < 0 || i >= history.length) return;
  historyIndex = i;
  scene.value = clone(history[i]);
  submitLayout(clone(scene.value));
}
async function flushCode() {
  await queue;
  if (!localDirty.value) return;
  busy.value++;
  try {
    const r = await api("project", "PUT", {
      revision: revision.value,
      source: source.value,
      scripts: scripts.value,
    });
    revision.value = r.revision;
    localDirty.value = false;
    const s = await api("project");
    if (s.scene) {
      scene.value = s.scene;
      remember();
    }
    toast("已提交验证");
  } finally {
    busy.value--;
  }
}
async function save() {
  if (discarding.value) return;
  try {
    await flushCode();
    await api("save", "POST");
    await poll();
    toast("项目已保存");
  } catch (e) {
    fail(e);
  }
}
async function discardDraft() {
  if (discarding.value || busy.value || runtimeBusy.value || sceneBusy.value || petImporting.value) return;
  const expectedRevision = revision.value;
  if (!window.confirm("放弃现在草稿，恢复成已应用？\n\n所有场景、脚本、资源、绑定及编辑器内尚未验证的改动都将被丢弃，已保存项目也会被替换。此操作无法撤销。屏幕继续播放当前版本。")) return;
  discarding.value = true;
  busy.value++;
  error.value = "";
  await queue.then(() => api("discard-draft", "POST", { revision: expectedRevision }))
    .then((s) => {
      hydrate(s);
      selected.value = null;
      selection.value = [];
      // [0.18.6] 像素模式退役，保留读取兼容，近期删除
      // gridConversion.value = null;
      gridSettingsOpen.value = false;
      rulesOpen.value = false;
      rulesDraft.value = [];
      if (!(scriptFile.value in scripts.value)) scriptFile.value = Object.keys(scripts.value)[0] || "";
      toast("已放弃草稿并恢复成已应用，项目已保存；屏幕继续播放");
    }).catch((e) => {
      error.value = e.message.includes("REVISION_CONFLICT")
        ? "恢复冲突：草稿已被其他操作修改，本次未放弃。请核对最新草稿后重试。"
        : "恢复失败：" + e.message;
    }).finally(() => {
      busy.value--;
      discarding.value = false;
    });
}
async function apply() {
  try {
    await queue;
    await api("apply", "POST", { revision: revision.value });
    toast("正在切换到新版本");
  } catch (e) {
    fail(e);
  }
}
async function output() {
  try {
    await api("output", "POST", { enabled: !state.value?.output.requested });
    await poll();
  } catch (e) {
    fail(e);
  }
}
async function mode() {
  try {
    await api("mode", "POST", { demo: !state.value.demo });
    await poll();
  } catch (e) {
    fail(e);
  }
}
async function audio() {
  try {
    await api("audio", "POST", { enabled: !state.value.audio_enabled });
    await poll();
    toast(
      "音频：" +
        (state.value.audio_enabled
          ? "已启用，请查看系统授权或数据状态"
          : "已关闭"),
    );
  } catch (e) {
    fail(e);
  }
}
async function newProject(blank: boolean) {
  if (!window.confirm("打开新项目？未保存的草稿将被替换。")) return;
  try {
    await queue;
    await api("template", "POST", { revision: revision.value, blank });
    hydrate(await api("project"));
  } catch (e) {
    fail(e);
  }
}
async function importProject(e: Event) {
  const input = e.target as HTMLInputElement;
  const f = input.files?.[0];
  if (!f) return;
  try {
    await queue;
    await api("import?revision=" + revision.value, "POST", f, true);
    hydrate(await api("project"));
    toast("已导入项目");
  } catch (e) {
    fail(e);
  }
  input.value = "";
}
async function importPet(e: Event) {
  const input = e.target as HTMLInputElement;
  const files = Array.from(input.files || []).filter(file => petFiles.includes(file.name));
  input.value = "";
  if (files.length !== 7 || new Set(files.map(file => file.name)).size !== 7) { error.value = "请选择包含指定七段 WebM 的目录，每段仅一份"; return; }
  if (files.some(file => file.size > 16 * 1024 * 1024)) { error.value = "每段 WebM 限 16 MiB"; return; }
  petImporting.value = true;
  const form = new FormData();
  for (const file of files) form.append("animation", file, file.name);
  // The existing UI error handler owns asynchronous failures and resets the busy state.
  await queue;
  await api("pets?revision=" + revision.value + "&id=" + encodeURIComponent(petId.value), "POST", form, true)
    .then(async () => { hydrate(await api("project")); toast("宠物已导入；在组件库手动添加透明宠物"); })
    .catch(fail).finally(() => { petImporting.value = false; });
}
async function uploadAsset(e: Event) {
  const input = e.target as HTMLInputElement;
  const f = input.files?.[0];
  if (!f) return;
  try {
    await queue;
    const r = await api(
      "assets?revision=" +
        revision.value +
        "&name=" +
        encodeURIComponent(f.name),
      "POST",
      f,
      true,
    );
    revision.value = r.revision;
    await poll();
    toast("图片已导入");
  } catch (e) {
    fail(e);
  }
  input.value = "";
}
async function reloadDisk() {
  if (
    !window.confirm(
      "重新载入磁盘文件？当前草稿将被替换，屏幕播放版本保持不变。",
    )
  )
    return;
  try {
    await queue;
    await api("reload", "POST", { revision: revision.value });
    hydrate(await api("project"));
  } catch (e) {
    fail(e);
  }
}
function addLua() {
  const name = "custom-" + Date.now().toString(36);
  scripts.value[name + ".lua"] =
    `return {\n api_version=1, id="${name}", name="我的组件", default_background="#162438",\n properties={title={type="string",default="你好，Trofeo"}},\n render=function(ctx)\n  return {\n   {type="text",x=6,y=6,width=ctx.size.width-12,text=ctx.props.title,font_size=math.min(28,ctx.size.height*.4),color="#7AC6FF"},\n  }\n end,\n}\n`;
  scriptFile.value = name + ".lua";
  codeTab.value = "lua";
  codeOpen.value = true;
  localDirty.value = true;
}
function suspendFrames() {
  clearTimeout(reconnect);
  if (ws) {
    ws.onclose = null;
    ws.close();
  }
}
function resumeFrames() {
  if (!closed && !document.hidden) connectFrames();
}
function visibility() {
  if (document.hidden) suspendFrames();
  else resumeFrames();
}
function connectFrames() {
  suspendFrames();
  ws = new WebSocket(
    `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/api/v1/frames${live.value ? "?live=1" : ""}`,
  );
  let rev = 0;
  ws.onmessage = (e) => {
    if (typeof e.data === "string") {
      try {
        rev = JSON.parse(e.data).revision;
      } catch {}
      return;
    }
    if (!live.value && rev < revision.value) return;
    const next = URL.createObjectURL(
      new Blob([e.data], { type: "image/jpeg" }),
    );
    const old = image.value;
    image.value = next;
    if (old) URL.revokeObjectURL(old);
  };
  ws.onclose = () => {
    if (!closed) reconnect = setTimeout(connectFrames, 1500);
  };
}
function toggleLive() {
  live.value = !live.value;
  if (reconnect) clearTimeout(reconnect);
  if (ws) {
    ws.onclose = null;
    ws.close();
  }
  connectFrames();
}
function keydown(e: KeyboardEvent) {
  if (discarding.value) return;
  if (e.key === "Escape" && hookOpen.value) { hookOpen.value = false; return; }
  if (e.key === "Escape" && panelOpen.value) {
    panelOpen.value = false;
    return;
  }
  if ((e.metaKey || e.ctrlKey) && e.key === "s") {
    e.preventDefault();
    save();
  }
  if (
    e.target instanceof HTMLInputElement ||
    e.target instanceof HTMLTextAreaElement ||
    e.target instanceof HTMLSelectElement ||
    (e.target as HTMLElement)?.closest(".cm-editor")
  )
    return;
  if ((e.metaKey || e.ctrlKey) && e.key === "z") {
    e.preventDefault();
    undo(e.shiftKey ? 1 : -1);
  }
  if ((e.key === "Delete" || e.key === "Backspace") && current.value) {
    e.preventDefault();
    remove();
  }
  if (
    current.value &&
    ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)
  ) {
    e.preventDefault();
    if (current.value.locked) return;
    const count = e.shiftKey ? 5 : 1;
    const dx =
      e.key === "ArrowLeft" ? -count : e.key === "ArrowRight" ? count : 0;
    const dy = e.key === "ArrowUp" ? -count : e.key === "ArrowDown" ? count : 0;
    const items = scene.value.components.filter(
      (c: any) =>
        (selection.value.length
          ? selection.value
          : [current.value.id]
        ).includes(c.id) && !c.locked,
    );
    batchTransform(
      moveGroup(
        items,
        current.value.id,
        current.value.x + dx * gridStep(scene.value),
        current.value.y + dy * gridStep(scene.value, "y"),
        scene.value,
      ).map(({ id, x, y }: any) => ({ id, x, y })),
    );
  }
}
let observer: ResizeObserver;
onMounted(async () => {
  try {
    const launchControls = new URLSearchParams(location.hash.slice(1)).get('panel') === '1';
    const token = new URLSearchParams(location.hash.slice(1)).get("token");
    if (token) {
      await api("session", "POST", { token });
      historyReplace();
    }
    hydrate(await api("project"));
    sourceCatalog.value = await api("sources");
    connectFrames();
    timer = setInterval(poll, 1200);
    await nextTick();
    observer = new ResizeObserver(
      (e) => (available.value = e[0].contentRect.width),
    );
    if (workspace.value) observer.observe(workspace.value);
    window.addEventListener("keydown", keydown);
    document.addEventListener("visibilitychange", visibility);
    window.addEventListener("trofeo-suspend-preview", suspendFrames);
    window.addEventListener("trofeo-resume-preview", resumeFrames);
    window.addEventListener("trofeo-open-panel-controls", openPanelControls);
    window.addEventListener("trofeo-runtime-mode", onRuntimeMode);
    if (launchControls) await openPanelControls();
  } catch (e) {
    fail(e);
  }
});
function historyReplace() {
  window.history.replaceState({}, "", location.pathname);
}
onBeforeUnmount(() => {
  closed = true;
  clearInterval(timer);
  suspendFrames();
  observer?.disconnect();
  window.removeEventListener("keydown", keydown);
  document.removeEventListener("visibilitychange", visibility);
  window.removeEventListener("trofeo-suspend-preview", suspendFrames);
  window.removeEventListener("trofeo-resume-preview", resumeFrames);
  window.removeEventListener("trofeo-open-panel-controls", openPanelControls);
  window.removeEventListener("trofeo-runtime-mode", onRuntimeMode);
  if (image.value) URL.revokeObjectURL(image.value);
});
</script>

<template>
  <div class="studio-shell" :inert="discarding">
    <header class="topbar">
      <div class="brand">
        <span class="brand-mark">t<span>•</span></span>
        <div>TROFEO <b>STUDIO</b><small>YOUR DISPLAY. YOUR CANVAS.</small></div>
      </div>
      <div class="project-name">
        <span class="project-icon">▧</span>{{ scene?.name || "Trofeo Studio"
        }}<span
          class="save-dot"
          :class="{ dirty: localDirty || revision !== state?.saved_revision }"
        ></span>
      </div>
      <div class="top-actions">
        <select v-if="state?.runtime" aria-label="运行模式" :value="state.runtime.mode"
          :disabled="runtimeBusy || runtimeStopped || busy > 0" @change="setRuntime(($event.target as HTMLSelectElement).value)">
          <option value="simple">简洁 · 仅 USB</option>
          <option value="webserver">Web Server · 浏览器</option>
          <option value="studio" :disabled="!state.runtime.studio_available">Studio · 独立窗口</option>
        </select>
        <span class="connection"
          ><i :class="{ online: connected }"></i
          >{{ connected ? "本地运行时" : "连接中" }}</span
        ><button @click="save" :disabled="busy > 0 || runtimeStopped">保存 <kbd>⌘S</kbd></button
        ><button @click="discardDraft"
          :disabled="!state || state.applied_revision === null || busy > 0 || runtimeStopped || runtimeBusy || sceneBusy || petImporting"
          :title="state?.applied_revision === null ? '尚无已应用版本，无法恢复草稿' : '用已应用项目替换全部草稿，并保存'">
          {{ discarding ? '正在恢复草稿…' : '放弃现在草稿，恢复成已应用' }}
        </button><button class="primary" @click="apply" :disabled="!canApply || runtimeStopped">
          ↗ 应用到屏幕
        </button>
      </div>
    </header>
    <div v-if="state && !runtimeStopped" class="scene-status" aria-label="场景播放状态">
      <span>预览：{{ state.scenes.scenes.find((s:any)=>s.id===state.scenes.preview)?.name }}</span>
      <span>LCD：{{ sceneName(state.playback.current) }} · {{ playbackSource[state.playback.source] || '默认' }}</span>
      <span>{{ state.playback.manual_hold ? '手动保持' : '自动规则可用' }}</span>
      <button @click="playScene()">恢复自动</button><button @click="openRules">自动切换规则</button>
    </div>
    <div v-if="rulesOpen" class="rules-overlay" @click.self="rulesOpen=false">
      <section class="rules-dialog" role="dialog" aria-label="自动切换规则">
        <h2>自动切换规则</h2>
        <p>规则随整个项目保存与应用。优先级越大越优先，同级按顺序；完成事件仅处理一次。</p>
        <label>最短停留（秒） <input aria-label="最短停留" type="number" min="1" max="300" v-model.number="dwellDraft" /></label>
        <article v-for="(rule,index) in rulesDraft" :key="rule.id" class="rule-row" :data-rule-id="rule.id">
          <label><input type="checkbox" v-model="rule.enabled" />启用</label>
          <select aria-label="规则触发来源" :value="rule.trigger.kind" @change="ruleKind(rule,($event.target as HTMLSelectElement).value)"><option value="time">时间段</option><option value="media">媒体状态</option><option value="agent">Agent 状态</option></select>
          <template v-if="rule.trigger.kind==='time'">
            <input aria-label="规则开始时间" type="time" :value="minuteToTime(rule.trigger.start_minute)" @change="rule.trigger.start_minute=timeToMinute(($event.target as HTMLInputElement).value)" />
            <input aria-label="规则结束时间" type="time" :value="minuteToTime(rule.trigger.end_minute)" @change="rule.trigger.end_minute=timeToMinute(($event.target as HTMLInputElement).value)" />
          </template>
          <select v-if="rule.trigger.kind==='agent'" aria-label="Agent provider" v-model="rule.trigger.provider"><option v-for="p in ['codex','claude','kimi','cursor','dsh']" :value="p">{{p}}</option></select>
          <select v-if="rule.trigger.kind==='media'" aria-label="媒体规则状态" v-model="rule.trigger.state"><option value="playing">播放</option><option value="paused">暂停</option><option value="stopped">停止</option></select>
          <select v-if="rule.trigger.kind==='agent'" aria-label="Agent 规则状态" v-model="rule.trigger.state" @change="rule.temporary_seconds=null"><option v-for="[value,label] in [['busy','忙碌'],['waiting_approval','等待授权'],['waiting_input','等待输入'],['completed','完成'],['error','错误'],['offline','离线']]" :value="value">{{label}}</option></select>
          <select aria-label="规则目标场景" v-model="rule.target"><option v-for="entry in state.applied_scenes" :value="entry.id">{{entry.name}}</option></select>
          <label>优先级 <input aria-label="规则优先级" type="number" v-model.number="rule.priority" /></label>
          <label v-if="rule.trigger.kind==='agent'&&rule.trigger.state==='completed'">临时显示 <select aria-label="完成事件时长" v-model="rule.temporary_seconds"><option :value="null">持续</option><option v-for="ttl in [5,10,30,60,120,300]" :value="ttl">{{ttl}} 秒</option></select></label>
          <button @click="rulesDraft.splice(index-1,2,rule,rulesDraft[index-1])" :disabled="index===0" aria-label="规则向前排序">上移</button>
          <button @click="rulesDraft.splice(index,2,rulesDraft[index+1],rule)" :disabled="index===rulesDraft.length-1" aria-label="规则下移">↓</button>
          <button @click="rulesDraft.splice(index,1)">删除规则</button>
          <small>运行状态：{{state.playback.reasons[rule.id] || '尚未应用或尚未评估'}}</small>
        </article>
        <div class="scene-actions"><button @click="newRule">新增规则</button><button @click="saveRules">保存规则到草稿</button><button @click="rulesOpen=false">关闭规则</button></div>
      </section>
    </div>
    <div v-if="runtimeStopped" class="runtime-sleep">
      <h2>简洁模式正在运行</h2>
      <p>USB 继续播放，Web 服务与 Studio 窗口已关闭。可以关闭此浏览器标签页。</p>
      <p>{{ state?.runtime?.studio_available ? '从菜单栏“运行模式”切回 Web Server 或 Studio。' : '在终端退出引擎后，用 --mode webserver 重新启动即可返回。' }}</p>
    </div>
    <div v-if="error" class="error-banner">
      {{ error }}<button @click="error = ''">关闭</button>
    </div>
    <div v-if="state?.disk_conflict" class="error-banner">
      磁盘项目与当前草稿存在冲突。<button @click="reloadDisk">从磁盘重载</button
      ><button @click="save">用草稿覆盖保存</button>
    </div>
    <div v-if="!state" class="loading">
      <div class="brand-mark">t•</div>
      <h2>{{ error ? "无法打开 Studio" : "正在连接你的画布" }}</h2>
      <p>请通过 App 或终端提供的完整链接打开。</p>
    </div>
    <div v-else-if="!runtimeStopped" class="editor-body">
      <aside class="sidebar">
        <nav class="side-tabs">
          <button
            v-for="[key, label] in [
              ['scenes', '场景'],
              ['components', '组件'],
              ['layers', '图层'],
              ['assets', '资源'],
            ]"
            :class="{ active: leftTab === key }"
            @click="leftTab = key"
          >
            {{ label }}
          </button>
        </nav>
        <div v-if="leftTab === 'scenes'" class="sidebar-content scene-list">
          <div class="section-label">项目场景</div>
          <p class="muted small">预览编辑草稿；切换到 LCD 仅播放已应用版本。</p>
          <button @click="sceneAction('new')" :disabled="sceneBusy" aria-label="新建场景">＋ 新建场景</button>
          <article v-for="(entry,index) in state.scenes.scenes" :key="entry.id" :data-scene-id="entry.id" :class="{chosen:entry.id===state.scenes.preview}">
            <input :aria-label="'场景名称 '+entry.id" :value="entry.name" @change="sceneAction('rename',entry.id,{name:($event.target as HTMLInputElement).value})" :disabled="sceneBusy" />
            <small>{{ entry.id===state.scenes.default ? '默认场景 · ' : '' }}{{ entry.id===state.scenes.preview ? '正在预览' : '' }}</small>
            <div class="scene-actions">
              <button @click="sceneAction('preview',entry.id)" :disabled="sceneBusy">预览</button>
              <button @click="playScene(entry.id)" :disabled="!state.applied_scenes.some((s:any)=>s.id===entry.id)">切换到 LCD</button>
              <button @click="sceneAction('copy',entry.id,{name:entry.name+' 副本'})" :disabled="sceneBusy">复制</button>
              <button @click="sceneAction('default',entry.id)" :disabled="sceneBusy||entry.id===state.scenes.default">设为默认</button>
              <button @click="moveScene(entry.id,-1)" :disabled="sceneBusy||index===0" aria-label="场景上移">↑</button>
              <button @click="moveScene(entry.id,1)" :disabled="sceneBusy||index===state.scenes.scenes.length-1" aria-label="场景下移">↓</button>
              <button @click="sceneAction('delete',entry.id)" :disabled="sceneBusy||state.scenes.scenes.length===1">删除</button>
            </div>
          </article>
          <button @click="openRules">自动切换规则</button>
        </div>
        <div v-if="leftTab === 'components'" class="sidebar-content">
          <div class="section-label">组件库 <span>LUA COMPONENTS</span></div>
          <p class="muted small">点击添加到画布，自由组合。</p>
          <div class="library-size-picker">
            <span>添加尺寸</span
            ><select v-model="addVariant">
              <option v-for="v in variants" :value="v">
                {{ v }}
              </option>
            </select>
          </div>
          <button class="component-tile" v-for="m in metas" @click="add(m)">
            <span class="component-glyph">{{
              m.id === "media.lyrics"
                ? "≋"
                : m.id.startsWith("weather.")
                ? "☀"
                : m.id.startsWith("media.")
                  ? "♫"
                  : m.id.includes("clock")
                    ? "◷"
                    : m.id.includes("image")
                      ? "▧"
                      : m.id.includes("text")
                        ? "T"
                        : m.id.includes("spectrum")
                          ? "▥"
                          : "◉"
            }}</span><span
              >{{ m.name }}<small>{{ m.id }}</small><small>{{ presetRect(addVariant,m).variant }} · {{scene?.canvas.grid.mode==='logical' ? gridSpan(presetRect(addVariant,m).width,scene) : presetRect(addVariant,m).width}}×{{scene?.canvas.grid.mode==='logical' ? gridSpan(presetRect(addVariant,m).height,scene,'y') : presetRect(addVariant,m).height}} {{scene?.canvas.grid.mode==='logical'?'格':'px'}}</small><small v-if="m.minimum_size">最小 mini · 160×80</small></span
            ><span class="tile-plus">+</span>
          </button>
          <button class="new-component" @click="addLua">
            ＋ 新建 Lua 组件
          </button>
          <button class="new-component" @click="openHookSetup">Agent 接入</button>
          <button class="new-component" @click="externalOpen=true">第三方数据</button>
          <p v-if="state?.pet_control?.enabled" class="small muted" aria-label="第三方独占状态">第三方独占 · {{state.pet_control.state}} · {{state.pet_control.source}}</p>
          <div class="sidebar-bottom">
            <div class="section-label">项目</div>
            <button @click="newProject(false)">↻ 打开 Zen 模板</button
            ><button @click="newProject(true)">＋ 空白项目</button
            ><label class="file-button"
              >↑ 导入项目 ZIP<input
                type="file"
                accept=".zip"
                @change="importProject" /></label
            ><a href="/api/v1/export">↓ 导出项目 ZIP</a>
          </div>
        </div>
        <div v-if="leftTab === 'layers'" class="sidebar-content">
          <div class="section-label">
            {{ scene?.components.length || 0 }} 个组件
          </div>
          <div
            class="layer-row"
            v-for="c in [...(scene?.components || [])].reverse()"
            :class="{ selected: selection.includes(c.id) || selected === c.id }"
            @click="selectCanvas(c.id, $event.shiftKey)"
          >
            <span
              >{{ state.components[c.component]?.name || c.component
              }}<small>{{ c.id }}</small></span
            ><button @click.stop="change(() => (c.visible = !c.visible))">
              {{ c.visible ? "◉" : "○" }}</button
            ><button @click.stop="reorder(c.id, 1)">↑</button
            ><button @click.stop="reorder(c.id, -1)">↓</button>
          </div>
        </div>
        <div v-if="leftTab === 'assets'" class="sidebar-content">
          <div class="section-label">图片资源</div>
          <label class="new-component file-button"
            >＋ 导入 PNG / JPEG<input
              type="file"
              accept="image/png,image/jpeg"
              @change="uploadAsset"
          /></label>
          <section aria-label="DSH 宠物导入" class="pet-import">
            <div class="section-label">透明宠物 · 内置 DSH / 可选导入</div>
            <p class="small">内置 DSH 已可直接使用：在组件库手动添加「透明宠物」。可选导入本地七段 WebM（需 ffprobe / ffmpeg），同名 dsh 优先使用项目素材。</p>
            <label>素材 ID <input v-model="petId" maxlength="48" :disabled="petImporting" /></label>
            <p class="small">素材：CC BY-NC-SA 4.0，署名、仅非商业、相同方式共享。原型：上善无形；DeepSeek 版设计：ZipZipPipe；动画：PC2005-cloud/dsh-pet 贡献者。代码 MIT 不适用于形象/动画。公开衍生须附原仓库地址。</p>
            <a href="https://github.com/PC2005-cloud/dsh-pet" target="_blank" rel="noreferrer">原作者仓库与素材许可</a>
            <label class="new-component file-button">{{ petImporting ? '正在离线转换…' : '＋ 选择本地 WebM 目录' }}<input type="file" webkitdirectory multiple :disabled="petImporting" @change="importPet" /></label>
            <p class="small">恢复内置版：在组件属性的「宠物素材」选择「内置 DSH（固定）」，保留已导入素材。保存/应用沿用原流程。</p>
            <div v-for="(pet, id) in state.pets" class="small pet-license"><strong>{{ id }} · {{ pet.origin === 'builtin' ? '内置' : '项目导入' }}</strong> · {{ pet.license }}<br />{{ pet.authors }}<br />{{ pet.changes }}</div>
          </section>
          <div v-for="name in assetImages" class="asset-tile">
            <img :src="'/api/v1/assets/' + encodeURIComponent(name)" /><small>{{
              name
            }}</small>
          </div>
          <p class="small muted">先导入图片，再为图片组件选择资源。</p>
        </div>
        <div class="sidebar-footer">
          <i class="lua-dot"></i> Lua 5.4 · Rust Renderer · MiSans<span
            >v{{ appVersion }}</span
          >
        </div>
      </aside>
      <main ref="workspace" class="workspace">
        <div class="appearance-toolbar">
          <strong>LCD 组件主题</strong>
          <label>亮暗
            <select aria-label="LCD 组件亮暗" :disabled="live || !scene || localDirty"
              :value="projectPalette ? 'macos-' + projectPalette.appearance : ''"
              @change="setProjectTheme(($event.target as HTMLSelectElement).value)">
              <option value="">原始配色</option>
              <option value="macos-light">亮色</option>
              <option value="macos-dark">暗色</option>
            </select>
          </label>
          <label>配色
            <select aria-label="LCD 组件配色" :disabled="live || !projectPalette || localDirty"
              :value="scene?.theme?.palette || ''"
              @change="setProjectTheme(($event.target as HTMLSelectElement).value)">
              <option v-if="!projectPalette" value="" disabled>选择亮色或暗色</option>
              <option v-for="p in palettes.filter(p => p.appearance === projectPalette?.appearance)" :key="p.id" :value="p.id">{{ p.name }}</option>
            </select>
          </label>
          <label>风格
            <select aria-label="LCD 卡片风格" :disabled="live || !projectPalette || localDirty"
              :value="scene?.theme?.style || 'macos'"
              @change="setProjectTheme(scene.theme.palette, ($event.target as HTMLSelectElement).value)">
              <option value="macos">macOS 圆角</option>
              <option value="metro">简约磁贴</option>
            </select>
          </label>
          <small class="muted">预览后点击“应用”输出到屏幕</small>
          <label class="studio-appearance">Studio 外观
            <select aria-label="Studio 外观" :value="uiSettings.appearance"
              @change="setUi('appearance', ($event.target as HTMLSelectElement).value)">
              <option value="system">跟随系统</option>
              <option value="light">明亮</option>
              <option value="dark">暗黑</option>
            </select>
          </label>
        </div>
        <div class="workspace-toolbar">
          <div class="breadcrumbs">
            项目 <span>/</span> <strong>主场景</strong
            ><span class="dimension"
              >{{ scene?.canvas.width }} × {{ scene?.canvas.height }}</span
            >
          </div>
          <div class="tools">
            <button title="撤销布局" @click="undo(-1)">↶</button
            ><button title="重做布局" @click="undo(1)">↷</button
            ><span class="tool-divider"></span
            ><button
              :class="{ active: grid }"
              @click="grid = !grid"
              title="显示网格"
            >
              ▦</button
            ><select
              aria-label="网格密度"
              title="选择格子大小，组件会重新吸附"
              :value="gridDensity"
              :disabled="live"
              @change="pickDensity(($event.target as HTMLSelectElement).value)"
            >
              <option v-for="d in logicalDensities" :value="`logical-${d.columns}`">{{ d.label }} · {{ d.columns }}×{{d.rows}}</option>
              <!-- [0.18.6] 像素模式退役，保留读取兼容，近期删除
              <option v-for="d in densities" :value="String(d.size)">
                进阶 · {{ d.size }}px
              </option>
              <option value="custom">
                自定义 · {{ scene?.canvas.grid?.size }}px
              </option>
              --></select
            ><button
              :class="{ active: gridSettingsOpen }"
              :disabled="live || !scene"
              @click="
                gridSettingsOpen
                  ? (gridSettingsOpen = false)
                  : openGridSettings()
              "
              title="设置格子大小和间距"
            >
              网格设置
            </button>
            <span
              class="snap-status"
              :title="`按网格移动；${scene?.canvas.grid?.fit ? '铺满画布' : '固定方格'}`"
              >{{scene?.canvas.grid.mode==='logical' ? `${scene.canvas.grid.columns}×${scene.canvas.grid.rows} 格` : `间距 ${scene?.canvas.grid?.gap || 0}px`}}</span
            ><button @click="zoom = null" title="适应窗口">适应</button
            ><select
              :value="zoom ?? 'fit'"
              @change="
                zoom =
                  ($event.target as HTMLSelectElement).value === 'fit'
                    ? null
                    : Number(($event.target as HTMLSelectElement).value)
              "
            >
              <option value="fit">{{ Math.round(scale * 100) }}%</option>
              <option v-for="s in [0.25, 0.5, 0.75, 1, 1.5]" :value="s">
                {{ s * 100 }}%
              </option>
            </select>
          </div>
        </div>
        <section
          v-if="gridSettingsOpen && scene"
          class="grid-settings"
          aria-label="网格设置"
        >
          <div class="grid-settings-heading">
            <strong>布局网格</strong
            ><span
              >{{ gridPreview.columns }} 列 × {{ gridPreview.rows }} 行</span
            ><button
              @click="gridSettingsOpen = false"
              aria-label="关闭网格设置"
            >
              ×
            </button>
          </div>
          <p>选择密度预览格子大小，点击应用修改草稿；组件之间和屏幕四周使用同一间距，可撤销。</p>
          <div class="grid-density-options"><button v-for="d in logicalDensities" @click="previewLogical(d.columns,d.rows,gridDraft.gap)">{{d.label}} · {{d.columns}}×{{d.rows}}</button></div>
          <div class="grid-settings-fields">
            <label>列数<input aria-label="网格列数" type="number" :value="gridDraft.columns" readonly /></label>
            <label>行数<input aria-label="网格行数" type="number" :value="gridDraft.rows" readonly /></label>
            <label>格间距（px）<input aria-label="格间距" type="number" min="0" max="64" step="1" v-model.number="gridDraft.gap" /></label>
            <button class="primary" @click="applyGridSettings" :disabled="live">应用网格</button>
          </div>
          <p>每格约 {{gridPreview.cellWidth.toFixed(1)}} × {{gridPreview.cellHeight.toFixed(1)}}px</p>
          <!-- [0.18.6] 像素模式退役，保留读取兼容，近期删除
          <details><summary>进阶 / 自定义像素网格</summary>
          <div class="grid-density-options">
            <button
              v-for="d in densities"
              :class="{ active: gridDraft.size === d.size }"
              @click="gridDraft.size = d.size"
            >
              {{ d.label }} <small>{{ d.size }}px</small>
            </button>
          </div>
          <label class="grid-fit-toggle"
            ><input
              type="checkbox"
              v-model="gridDraft.fit"
            />铺满画布（自动分配余边）</label
          >
          <p class="grid-fit-info">
            每格约 {{ gridPreview.cellWidth.toFixed(1) }} ×
            {{ gridPreview.cellHeight.toFixed(1) }}px · 右侧余边
            {{ (scene.canvas.width - gridPreview.width).toFixed(0) }}px ·
            底部余边
            {{ (scene.canvas.height - gridPreview.height).toFixed(0) }}px
          </p>
          <div class="grid-settings-fields">
            <label
              >格子边长（px）<input
                aria-label="格子边长"
                type="number"
                min="8"
                :max="gridMax"
                step="1"
                v-model.number="gridDraft.size"
            /></label>
            <label
              >格间距（px）<input
                aria-label="格间距"
                type="number"
                min="0"
                max="64"
                step="1"
                v-model.number="gridDraft.gap"
            /></label>
            <button class="primary" @click="applyGridSettings" :disabled="live">
              应用网格
            </button>
          </div>
          <p>
            应用后切换为进阶模式，保留像素位置与尺寸输入，可撤销。
          </p></details>
          -->
        </section>
        <div class="preview-mode">
          <div>
            <button :class="{ active: !live }" @click="live && toggleLive()">
              编辑草稿</button
            ><button :class="{ active: live }" @click="!live && toggleLive()">
              已应用画面
            </button>
          </div>
          <span>{{ statusText }}</span>
        </div>
        <div v-if="selection.length > 1" class="selection-tools">
          <span>已选 {{ selection.length }} 个组件</span
          ><button @click="align('left')">左对齐</button
          ><button @click="align('top')">上对齐</button
          ><button
            @click="align('distribute')"
            :disabled="selection.length < 3"
          >
            水平等间距
          </button>
        </div>
        <div class="canvas-area">
          <div class="canvas-caption">
            <span>{{ live ? "LIVE OUTPUT" : "SCENE 01" }} <i></i></span
            ><span>{{ live ? "屏幕正在播放的版本" : "草稿预览" }}</span>
          </div>
          <CanvasEditor
            :theme-key="resolvePalette(uiSettings,systemDark).id"
            v-if="scene"
            :scene="scene"
            :metadata="state.components"
            :selected="selected"
            :selection="selection"
            :image="image"
            :scale="scale"
            :grid="grid"
            :live="live"
            @select="selectCanvas"
            @transform="transform"
            @transform-many="batchTransform"
          />
          <div v-else class="invalid-scene">
            TOML 配置需要修复。请打开源码编辑器。
          </div>
          <div class="canvas-caption bottom">
            <span>1920 : 462</span
            ><span>{{
              live
                ? "关闭编辑窗口后，输出继续运行"
                : "Shift 多选 · 方向键按格移动 · 允许图层叠加"
            }}</span>
          </div>
        </div>
        <div class="runtime-strip">
          <div>
            <span class="section-label">数据模式</span
            ><button class="mode-pill" @click="mode">
              <i :class="{ demo: state.demo }"></i
              >{{ state.demo ? "模拟数据" : "实时数据" }} ⇄
            </button>
          </div>
          <div>
            <span class="section-label">渲染耗时</span
            ><strong
              >{{ Number(state.render_ms).toFixed(1) }}
              <small>ms</small></strong
            >
          </div>
          <div>
            <span class="section-label">系统音频</span
            ><button
              class="mode-pill"
              @click="audio"
              :title="state.data['audio.status']"
            >
              {{ state.audio_enabled ? "关闭采集" : "启用采集" }}
            </button>
          </div>
          <button v-if="state.acceleration" class="mode-pill" @click="accelerationOpen = true">渲染加速</button>
          <div>
            <span class="section-label">屏幕连接</span
            ><strong class="output-label">{{ state.output.status }}</strong>
          </div>
          <div class="panel-shortcut">
            <span class="section-label"
              >{{ displayMode(state.display) }} ·
              {{
                state.display?.effective_brightness ??
                state.display?.brightness ??
                100
              }}%</span
            >
            <button class="mode-pill" @click="openPanelControls">
              面板控制
            </button>
          </div>
          <button
            class="output-button"
            :class="{ running: state.output.requested }"
            @click="output"
          >
            {{ state.output.requested ? "■ 停止输出" : "▶ 开始输出" }}
          </button>
        </div>
        <div v-if="accelerationOpen" class="panel-overlay" @click.self="accelerationOpen = false">
          <section class="panel-controls" aria-label="渲染加速">
            <div class="panel-heading"><h2>渲染加速</h2><button aria-label="关闭渲染加速" @click="accelerationOpen = false">×</button></div>
            <label class="panel-field">JPEG 编码后端
              <select aria-label="JPEG 编码后端" :value="state.acceleration.settings.encoding" :disabled="accelerationBusy"
                @change="setAcceleration('encoding', ($event.target as HTMLSelectElement).value)">
                <option value="auto">自动</option><option value="hardware">硬件优先</option><option value="software">仅软件</option>
              </select>
            </label>
            <p class="small" aria-label="JPEG 编码状态" :data-state="state.acceleration.encoding.state">{{healthLabels[state.acceleration.encoding.state]}} · {{state.acceleration.encoding.message}}</p>
            <label class="panel-field">GPU 加速
              <select aria-label="GPU 加速" :value="state.acceleration.settings.gpu" :disabled="accelerationBusy"
                @change="setAcceleration('gpu', ($event.target as HTMLSelectElement).value)">
                <option value="auto">自动</option><option value="on">开</option><option value="off">关</option>
              </select>
            </label>
            <p class="small" aria-label="GPU 加速状态" :data-state="state.acceleration.gpu.state">{{healthLabels[state.acceleration.gpu.state]}} · {{state.acceleration.gpu.message}}</p>
            <p class="small muted">GPU 用于毛玻璃背景的全分辨率模糊。硬件不可用时自动使用软件路径。两项独立设置，立即生效并保存在本机。</p>
          </section>
        </div>
        <div
          v-if="panelOpen"
          class="panel-overlay"
          @click.self="panelOpen = false"
        >
          <form
            class="panel-controls"
            aria-label="面板控制"
            @submit.prevent="applyPanelControls"
          >
            <div class="panel-heading">
              <h2>面板控制</h2>
              <button
                type="button"
                aria-label="关闭面板控制"
                @click="panelOpen = false"
              >
                ×
              </button>
            </div>
            <p class="small muted">
              软件亮度 · 当前
              {{
                state.display?.effective_brightness ??
                state.display?.brightness
              }}% · {{ displayMode(state.display) }}
              · {{ state.output.status }}
            </p>
            <label class="panel-toggle"
              ><input
                type="checkbox"
                v-model="panelDraft.screen_off"
              />关闭屏幕（黑屏）</label
            >
            <p class="small muted">
              手动保持黑屏，背光仍开启；取消后按定时规则恢复画面。
            </p>
            <label class="panel-field"
              >常规亮度 <span>{{ panelDraft.brightness }}%</span
              ><input
                aria-label="常规亮度"
                type="range"
                min="1"
                max="100"
                step="1"
                v-model.number="panelDraft.brightness"
            /></label>
            <div class="panel-divider"></div>
            <label class="panel-toggle"
              ><input
                type="checkbox"
                v-model="panelDraft.schedule.enabled"
              />启用定时亮度</label
            >
            <div class="panel-fields">
              <label
                >开始时间<input
                  aria-label="开始时间"
                  type="time"
                  required
                  :value="minuteToTime(panelDraft.schedule.start_minute)"
                  @input="
                    panelDraft.schedule.start_minute =
                      timeToMinute(($event.target as HTMLInputElement).value) ??
                      NaN
                  "
              /></label>
              <label
                >结束时间<input
                  aria-label="结束时间"
                  type="time"
                  required
                  :value="minuteToTime(panelDraft.schedule.end_minute)"
                  @input="
                    panelDraft.schedule.end_minute =
                      timeToMinute(($event.target as HTMLInputElement).value) ??
                      NaN
                  "
              /></label>
              <label
                >定时亮度（%）<input
                  aria-label="定时亮度"
                  type="number"
                  min="1"
                  max="100"
                  required
                  v-model.number="panelDraft.schedule.brightness"
              /></label>
            </div>
            <p class="small muted">
              按电脑本地时间，每天重复，支持跨午夜。时段内使用定时亮度，结束后恢复常规亮度。
            </p>
            <div class="panel-divider"></div>
            <label class="panel-toggle"
              ><input type="checkbox" v-model="panelDraft.off_schedule.enabled"
              />启用定时关闭屏幕</label
            >
            <div class="panel-fields two-columns">
              <label
                >黑屏开始时间<input
                  aria-label="黑屏开始时间"
                  type="time"
                  required
                  :value="minuteToTime(panelDraft.off_schedule.start_minute)"
                  @input="panelDraft.off_schedule.start_minute = timeToMinute(($event.target as HTMLInputElement).value) ?? NaN"
              /></label>
              <label
                >黑屏结束时间<input
                  aria-label="黑屏结束时间"
                  type="time"
                  required
                  :value="minuteToTime(panelDraft.off_schedule.end_minute)"
                  @input="panelDraft.off_schedule.end_minute = timeToMinute(($event.target as HTMLInputElement).value) ?? NaN"
              /></label>
            </div>
            <p class="small muted">
              两项可同时开启，时段重叠时黑屏优先。黑屏结束后，仍在定时亮度时段则恢复定时亮度，否则恢复常规亮度；手动黑屏保持不变，已停止输出不会自动启动。
            </p>
            <div class="panel-divider"></div>
            <label class="panel-field"
              >刷新频率<select
                aria-label="刷新频率"
                v-model="panelDraft.refresh_fps"
              >
                <option :value="null">跟随项目</option>
                <option
                  v-for="fps in [1, 2, 5, 10, 12, 15, 20, 30]"
                  :value="fps"
                >
                  {{ fps }} FPS
                </option>
              </select></label
            >
            <label class="panel-toggle"
              ><input
                type="checkbox"
                v-model="panelDraft.adaptive_refresh"
              />空闲时自动降低刷新率</label
            >
            <p class="small muted">
              同时控制预览和上屏的目标帧率，实际速度受渲染和 USB
              性能影响。设置立即生效并保存在本机。
            </p>
            <p v-if="panelValidation" class="panel-error">
              {{ panelValidation }}
            </p>
            <div class="panel-actions">
              <button type="button" @click="panelOpen = false">取消</button
              ><button
                class="primary"
                type="submit"
                :disabled="!!panelValidation || panelBusy"
              >
                {{ panelBusy ? "保存中…" : "保存并生效" }}
              </button>
            </div>
          </form>
        </div>
        <ExternalPanel v-if="externalOpen" :request="api" :can-bind="!!current&&!controlBindingsLocked" @close="externalOpen=false" @changed="refreshSources(); poll()" @bind="bindExternal" />
        <div v-if="hookOpen" class="panel-overlay" @click.self="hookOpen=false">
          <section class="panel-controls hook-setup" aria-label="Agent 接入">
            <div class="panel-heading"><h2>Agent 接入</h2><button type="button" aria-label="关闭 Agent 接入" @click="hookOpen=false">×</button></div>
            <p class="small muted">Hook 优先，本地会话日志回退。显示当前任务、工具、项目和等待状态。</p>
            <table class="hook-status"><tbody><tr v-for="agent in state.data['agents.snapshots'] ?? []" :key="agent.provider"><td>{{agent.name}}</td><td>{{agent.status}}</td><td>{{agent.source}}</td></tr></tbody></table>
            <div class="panel-divider"></div>
            <label class="panel-field">Hook 客户端<select aria-label="Hook 客户端" v-model="hookProvider" :disabled="hookBusy" @change="loadHookConfig"><option value="codex">Codex</option><option value="claude">Claude Code</option></select></label>
            <p class="small muted">点击“自动安装”将备份并合并配置至 <strong>{{hookConfig?.target}}</strong>，保留其他设置和 Hook；也可复制或下载下方配置手动接入。</p>
            <div class="panel-actions"><button type="button" :disabled="hookBusy || !hookConfig" @click="downloadHookConfig">下载配置</button><button type="button" :disabled="hookBusy || !hookConfig" @click="copyHookConfig">复制配置</button><button type="button" class="primary" aria-label="自动安装 Hook" :disabled="hookBusy || !hookConfig" @click="autoInstallHook">{{ hookInstalling ? '安装中…' : '自动安装' }}</button></div>
            <div v-if="hookInstallResult" class="hook-install-result" role="status">
              <p>{{ hookInstallResult.message }}</p><p>配置：{{ hookInstallResult.target }}</p>
              <p v-if="hookInstallResult.backup">原配置备份：{{ hookInstallResult.backup }}</p>
            </div>
            <p v-if="hookInstallError" class="panel-error" role="alert">{{ hookInstallError }}</p>
            <p v-if="hookProvider==='codex'" class="small muted">Codex 使用 /hooks 审核并信任配置。授权请求在自动审批路由确定前显示“授权审核中”；明确需要用户处理时才标记“等待授权”。</p>
            <p v-else class="small muted">Claude Code 的 PermissionRequest / permission_prompt 显示等待授权，提问显示等待回答，工具结束或任务完成后自动恢复状态。</p>
            <textarea class="hook-config" aria-label="Hook 配置" readonly :value="JSON.stringify(hookConfig?.config ?? {}, null, 2)"></textarea>
            <p class="small muted">只向本机写入状态和简短可见摘要，运行失败也不拦截工具，不批准或拒绝任何操作。Kimi、DSH 的授权状态可直接读取本地事件，Cursor 使用会话日志。</p>
          </section>
        </div>
        <div class="code-drawer" :class="{ open: codeOpen }">
          <div class="drawer-bar">
            <button @click="codeOpen = !codeOpen">
              {{ codeOpen ? "⌄" : "⌃" }} 开发面板
            </button>
            <div v-if="codeOpen" class="drawer-tabs">
              <button
                :class="{ active: codeTab === 'toml' }"
                @click="codeTab = 'toml'"
              >
                project.toml</button
              ><button
                :class="{ active: codeTab === 'lua' }"
                @click="codeTab = 'lua'"
              >
                Lua 组件</button
              ><button
                :class="{ active: codeTab === 'errors' }"
                @click="codeTab = 'errors'"
              >
                诊断
                <span v-if="state.diagnostics.length">{{
                  state.diagnostics.length
                }}</span>
              </button>
            </div>
            <span class="drawer-status">{{
              state.diagnostics.length ? "⚠ 校验未通过" : "● 渲染就绪"
            }}</span>
          </div>
          <div v-if="codeOpen" class="drawer-content">
            <template v-if="codeTab !== 'errors'"
              ><div class="source-toolbar">
                <select v-if="codeTab === 'lua'" v-model="scriptFile">
                  <option v-for="(_, file) in scripts" :value="file">
                    {{ file }}
                  </option></select
                ><span v-else class="small muted">配置与可视化画布双向同步</span
                ><button
                  class="primary"
                  @click="flushCode().catch(fail)"
                  :disabled="!localDirty || busy > 0"
                >
                  验证草稿
                </button>
              </div>
              <CodeEditor
                v-model="code"
                :language="codeTab === 'lua' ? 'lua' : 'toml'"
            /></template>
            <div v-else class="diagnostics">
              <p v-if="!state.diagnostics.length">
                暂无错误。可以继续编辑或应用场景。
              </p>
              <pre v-for="d in state.diagnostics">{{ d }}</pre>
            </div>
          </div>
        </div>
      </main>
      <aside class="inspector">
        <div class="inspector-heading">
          <span>{{ current ? "组件属性" : "场景设置" }}</span><span
            class="muted"
            >{{ current ? "◈" : "▧" }}</span
          >
        </div>
        <template v-if="current"
          ><div class="selected-heading">
            <strong>{{ meta?.name || current.component }}</strong><small>{{
              current.id
            }}</small>
          </div>
          <p v-if="controlBindingsLocked" class="small muted" aria-label="组件独占控制状态">第三方独占控制 · {{state.pet_control.state}}。Agent 提供方与原绑定已暂停，退出后恢复。</p>
          <p v-if="current.component === 'pet.dsh' && current.props.fit === 'cover'" class="small muted">填满裁切可能裁掉头发、裙摆、扇子或特效边缘；完整显示保留安全视窗。</p>
          <section v-if="current.component === 'usage.subscription'" class="agent-setup" aria-label="订阅用量配置引导">
            <p class="small muted">仅已应用且正在播放的启用组件采集；草稿不会查询账号。刷新失败保留上次成功值并标记 STALE。</p>
            <p class="small muted" v-if="current.props.source === 'OpenUsage'">需要 OpenUsage 0.8 的 openusage.limits.v2 缓存。请在其设置 → Advanced → Command Line 安装 CLI；此组件不会刷新、登录或启动 OpenUsage。</p>
            <p class="small muted" v-else-if="current.props.source === 'CodexBar'">请在 CodexBar Settings → Advanced → Install CLI 安装 CLI，并自行配置提供方。CLI 可能刷新数据、复用自身凭证与缓存；Studio 不读取这些文件，不启动 CodexBar App。</p>
            <p class="small muted" v-else>使用已安装 Codex CLI 的官方 app-server 读取订阅额度；请先单独使用 ChatGPT 登录。仅 API Key 无订阅窗口。不发送模型请求。</p>
            <p class="small muted">不接收账号、邮箱、凭证、命令或路径；Claude 等通过 OpenUsage 或 CodexBar 展示，未实现其原生适配。</p>
            <p class="small muted" v-if="current.props.source === 'CodexBar' && current.props.provider === 'deepseek'">DeepSeek 显示人民币余额，不换算为百分比；账号标签与使用明细不进入 Studio。</p>
          </section>
          <section v-if="current.component === 'agent.card' && meta?.properties.provider" class="agent-setup" aria-label="Agent 选择与接入">
            <label class="property-row"><span>监控 Agent</span>
              <select aria-label="监控 Agent" :value="agentProvider" :disabled="controlBindingsLocked" @change="selectAgent(($event.target as HTMLSelectElement).value)">
                <option v-for="name in agentOptions" :value="name">{{ name === '按数据绑定' ? '自定义（高级绑定）' : name }}</option>
              </select>
            </label>
            <p class="small muted" v-if="!controlBindingsLocked&&agentProvider === '自动'">自动显示最需要关注的 Agent。</p>
            <p v-if="!controlBindingsLocked" class="agent-hook-message" :class="{missing: ['not_installed', 'unreadable'].includes(selectedAgent?.hook_status ?? '')}">
              {{ agentProvider === '按数据绑定' ? '当前使用自定义绑定，选择 Agent 即可恢复自动接入。' : selectedAgent?.hook_message || '正在读取 Agent 接入状态…' }}
            </p>
            <button v-if="!controlBindingsLocked&&['not_installed', 'unreadable'].includes(selectedAgent?.hook_status ?? '')" class="edit-script"
              @click="hookProvider = selectedAgent!.provider; openHookSetup()">
              {{ selectedAgent?.hook_status === 'not_installed' ? '安装 Hook' : '检查 Hook 配置' }}
            </button>
          </section>
          <nav class="side-tabs">
            <button
              :class="{ active: rightTab === 'design' }"
              @click="rightTab = 'design'"
            >
              设计</button
            ><button
              :class="{ active: rightTab === 'data' }"
              @click="rightTab = 'data'"
            >
              {{ current.component === 'agent.card' ? '高级绑定' : '数据绑定' }}
            </button>
          </nav>
          <div v-if="rightTab === 'design'" class="inspector-content">
            <section v-if="current.component === 'weather.current' && meta?.properties.use_device_location" class="weather-location" aria-label="天气设备定位">
              <div class="section-label">天气地点</div>
              <label class="property-row"><span>手动城市 / 定位失败时使用</span><input aria-label="天气手动城市" type="text" maxlength="64" v-model.lazy="weatherCity" /></label>
              <label class="property-row"><span>使用设备位置（可选）</span><input type="checkbox" aria-label="使用设备位置" :checked="current.props.use_device_location || locationPending === current.id" :disabled="locationBusy || state?.location?.request_pending" @change="($event.target as HTMLInputElement).checked ? requestWeatherLocation() : prop('use_device_location', false)" /></label>
              <p class="small muted" role="status">{{weatherLocationMessage}}</p>
              <p class="small muted">{{ state?.location?.native_available ? '开启后由 Mac 后台每小时单次更新，简洁模式也有效。仅保存最近位置；清除后停止获取。' : '当前命令行服务使用浏览器单次定位，关闭页面后不会自动更新。使用原生 App 可启用后台定位。' }}</p>
              <button class="edit-script" :disabled="locationBusy" @click="requestWeatherLocation">{{locationPending ? '正在定位…' : '获取 / 更新设备位置'}}</button>
              <button v-if="state.location?.coordinates" class="edit-script" :disabled="locationBusy" @click="clearDeviceLocation">清除本机定位</button>
              <p v-if="locationError" class="panel-error" role="alert">{{locationError}}</p>
              <div class="inspector-divider"></div>
            </section>

            <div class="section-label">尺寸档位</div>
            <div class="size-presets">
              <button
                v-for="v in componentVariants(meta)"
                :class="{
                  active:
                    (current.variant ||
                      inferVariant(current.width, current.height, scene)) === v,
                }"
                :disabled="current.locked"
                @click="setVariant(v)"
              >
                {{ v }} · {{scene.canvas.grid.mode==='logical' ? gridSpan(presetRect(v,meta).width,scene) : presetRect(v,meta).width}}×{{scene.canvas.grid.mode==='logical' ? gridSpan(presetRect(v,meta).height,scene,'y') : presetRect(v,meta).height}} {{scene.canvas.grid.mode==='logical'?'格':'px'}}
              </button>
            </div>
            <p v-if="meta?.minimum_size" class="small muted" aria-label="宠物最小尺寸">nano 已于 0.18.0 移除，最小 mini（160×80）。旧 nano 可继续渲染；编辑请先选择 mini 或更大档位。</p>
            <p class="small muted">
              矩形 · {{ gridSpan(current.width, scene) }} ×
              {{ gridSpan(current.height, scene, "y") }} 格
            </p>
            <div class="section-label">位置与尺寸 · {{scene.canvas.grid.mode==='logical'?'格':'px'}}</div>
            <div class="geometry-grid">
              <label
                v-for="[k, l] in [
                  ['x', 'X'],
                  ['y', 'Y'],
                  ['width', 'W'],
                  ['height', 'H'],
                ].filter(([k])=>!currentFootprint || k==='x' || k==='y')"
                ><span>{{ l }}</span
                ><input
                  type="number"
                  :value="geometryValue(k)"
                  :step="scene.canvas.grid.mode==='logical'?1:scene?.canvas.grid?.fit ? 1 : gridStep(scene)"
                  :min="k === 'width' || k === 'height' ? geometryMinimum(k) : 0"
                  :disabled="current.locked"
                  @change="
                    geometryField(k, Number(($event.target as HTMLInputElement).value))
                  "
              /></label>
            </div>
            <div class="toggle-row">
              <label
                ><input
                  type="checkbox"
                  :checked="current.visible"
                  @change="
                    field(
                      'visible',
                      ($event.target as HTMLInputElement).checked,
                    )
                  "
                />可见</label
              ><label
                ><input
                  type="checkbox"
                  :checked="current.locked"
                  @change="
                    field('locked', ($event.target as HTMLInputElement).checked)
                  "
                />锁定</label
              >
            </div>
            <div class="inspector-divider"></div>
            <div class="section-label">背景与叠加</div>
            <section class="corner-settings" aria-label="组件圆角">
              <label class="property-row"><span>统一圆角 · px <small>{{current.corner_radii ? '自定义' : '跟随主题'}}</small></span><input type="number" aria-label="统一圆角" min="0" max="4096" step="1" placeholder="各角不同" v-model.lazy="unifiedCornerRadius" /></label>
              <div class="geometry-grid corner-grid"><label v-for="corner in [{index:0,label:'左上'},{index:1,label:'右上'},{index:3,label:'左下'},{index:2,label:'右下'}]" :key="corner.index"><span>{{corner.label}}</span><input type="number" :aria-label="corner.label + '圆角'" min="0" max="4096" step="1" v-model.lazy="cornerInputs[corner.index].value" /></label></div>
              <p class="small muted">0 为直角，超出组件尺寸时按比例缩小。</p>
              <button class="edit-script" :disabled="!current.corner_radii" @click="field('corner_radii', null)">恢复主题默认圆角</button>
            </section>
            <label class="property-row"><span>显示边框</span>
              <input aria-label="显示边框" type="checkbox" :checked="current.show_border ?? true"
                @change="field('show_border', ($event.target as HTMLInputElement).checked)" />
            </label>
            <label class="property-row"><span>毛玻璃背景</span>
              <input aria-label="毛玻璃背景" type="checkbox" :checked="current.frosted_glass ?? false"
                @change="field('frosted_glass', ($event.target as HTMLInputElement).checked)" />
            </label>
            <label class="property-row"
              ><span>背景颜色</span>
              <div class="color-field">
                <input
                  type="color"
                  :value="backgroundColor.slice(0, 7)"
                  @input="
                    field(
                      'background',
                      ($event.target as HTMLInputElement).value + backgroundColor.slice(7),
                    )
                  "
                /><input
                  aria-label="背景 RGBA"
                  :value="backgroundColor"
                  @change="
                    field(
                      'background',
                      ($event.target as HTMLInputElement).value,
                    )
                  "
                /></div
            ></label>
            <label class="property-row">
              <span>背景透明度 <strong>{{ backgroundTransparency }}%</strong></span>
              <div class="opacity-field">
                <input aria-label="背景透明度" type="range" min="0" max="100" step="1"
                  :value="backgroundTransparency"
                  @input="setBackgroundTransparency(Number(($event.target as HTMLInputElement).value))" />
                <input aria-label="背景透明度百分比" type="number" min="0" max="100" step="1"
                  :value="backgroundTransparency"
                  @change="setBackgroundTransparency(Number(($event.target as HTMLInputElement).value))" />
              </div>
              <small>0% 不透明 · 100% 完全透明，仅影响背景</small>
            </label>
            <label class="property-row"
              ><span
                >整体不透明度
                {{ Math.round((current.opacity ?? 1) * 100) }}%</span
              ><input
                aria-label="整体不透明度"
                type="range"
                min="0"
                max="1"
                step="0.05"
                :value="current.opacity ?? 1"
                @input="
                  field(
                    'opacity',
                    Number(($event.target as HTMLInputElement).value),
                  )
                "
            /></label>
            <div class="component-actions">
              <button @click="stack('front')">置于顶层</button
              ><button @click="stack('back')">置于底层</button>
            </div>
            <p class="small muted">上层覆盖下层，透明区域显示下层内容。</p>
            <div class="inspector-divider"></div>
            <section v-if="current.component === 'media.now_playing'" class="player-settings" aria-label="播放器允许名单">
              <div class="section-label">允许的播放器</div>
              <p class="small muted">默认显示常见影音播放器。本机共用，修改立即生效，歌词跟随同一来源。</p>
              <details class="builtin-players">
                <summary>常见影音播放器 · {{ builtinPlayers.filter(p => p.allowed).length }}/{{ builtinPlayers.length }}</summary>
                <div class="player-checks">
                  <label v-for="p in builtinPlayers" :key="p.id"><input type="checkbox" :aria-label="'允许播放器 ' + p.name" :checked="p.allowed" :disabled="playerBusy" @change="setPlayerAllowed(p.id, ($event.target as HTMLInputElement).checked)" />{{p.name}}</label>
                </div>
              </details>
              <ul v-if="extraPlayers.length" class="extra-players"><li v-for="p in extraPlayers" :key="p.id"><span>{{p.name}}</span><button :aria-label="'移除播放器 ' + p.name" :disabled="playerBusy" @click="setPlayerAllowed(p.id, false)">移除</button></li></ul>
              <label class="property-row"><span>添加其他播放来源</span><select aria-label="曾经播放的来源" v-model="playerToAdd" :disabled="playerBusy || !playerHistory.length"><option value="">{{playerHistory.length ? '从播放历史选择' : '暂无其他播放来源'}}</option><option v-for="p in playerHistory" :key="p.id" :value="p.id">{{p.name}}</option></select></label>
              <button class="edit-script" :disabled="playerBusy || !playerToAdd" @click="setPlayerAllowed(playerToAdd, true)">添加到允许名单</button>
              <p class="small muted">其他 App 向系统提供过播放信息后，会出现在这里。历史只记录来源名称，不保存曲目。</p>
              <div class="inspector-divider"></div>
            </section>
            <div class="section-label">组件样式</div>
            <template v-for="(p, key) in meta?.properties">
            <label v-if="(current.component !== 'agent.card' || key !== 'provider') && (current.component !== 'weather.current' || (key !== 'use_device_location' && key !== 'city'))" class="property-row"
              ><span>{{ p.label ?? key }}</span
              ><input
                v-if="p.type === 'boolean'"
                type="checkbox"
                :disabled="controlBindingsLocked&&key==='react_to_agents'"
                :checked="current.props[key] ?? p.default"
                @change="
                  prop(String(key), ($event.target as HTMLInputElement).checked)
                " />
              <div
                v-else-if="p.kind === 'color' || p.type === 'color'"
                class="color-field"
              >
                <input
                  type="color"
                  :value="current.props[key] ?? p.default"
                  @input="
                    prop(String(key), ($event.target as HTMLInputElement).value)
                  "
                /><input
                  :value="current.props[key] ?? p.default"
                  @change="
                    prop(String(key), ($event.target as HTMLInputElement).value)
                  "
                />
              </div>
              <select
                v-else-if="p.type === 'enum'"
                :disabled="controlBindingsLocked&&key==='provider'"
                :value="current.props[key] ?? p.default"
                @change="
                  prop(String(key), ($event.target as HTMLSelectElement).value)
                "
              >
                <option v-for="o in p.options?.filter((o: string) => current.component !== 'usage.subscription' || key !== 'provider' || current.props.source === 'CodexBar' || !['kimi','opencodego','deepseek'].includes(o))" :value="o">{{ current.component === 'pet.dsh' && key === 'fit' ? (o === 'cover' ? '填满裁切（cover）' : '完整显示（contain）') : current.component === 'pet.dsh' && key === 'provider' && o === 'any' ? '任意 Agent（活动优先）' : o }}</option></select
              ><select
                v-else-if="p.type === 'pet'"
                :value="current.props[key] ?? p.default"
                @change="prop(String(key), ($event.target as HTMLSelectElement).value)"
              >
                <option value="">未选择素材</option>
                <option v-for="(pet, id) in state.pets" :value="id">{{ id === 'builtin:dsh' ? '内置 DSH（固定）' : id + (pet.origin === 'builtin' ? '（内置默认）' : '（项目导入优先）') }} · {{ pet.license }}</option></select
              ><select
                v-else-if="p.type === 'asset'"
                :value="current.props[key] ?? p.default"
                @change="
                  prop(String(key), ($event.target as HTMLSelectElement).value)
                "
              >
                <option value="">选择资源</option>
                <option v-for="a in state.assets">{{ a }}</option></select
              ><input
                v-else
                :type="p.type === 'number' ? 'number' : 'text'"
                :min="p.min"
                :max="p.max"
                :value="current.props[key] ?? p.default"
                @change="
                  prop(
                    String(key),
                    p.type === 'number'
                      ? Number(($event.target as HTMLInputElement).value)
                      : ($event.target as HTMLInputElement).value,
                  )
                "
            /></label>
            </template>
            <p v-if="current.component === 'pet.dsh'&&!controlBindingsLocked" class="small muted" aria-label="独立宠物说明">宠物始终独立播放休闲动作。默认响应任意 Agent，活动优先；关闭「响应 Agent」或将 state 绑定设为「不绑定」即可独立运行。手动绑定优先。自动裁剪使用当前动作的全帧安全范围，完整画面可查看原图。</p>
            <button
              v-if="meta && scripts[meta.file] !== undefined"
              class="edit-script"
              @click="
                codeTab = 'lua';
                scriptFile = meta.file;
                codeOpen = true;
              "
            >
              〈/〉 编辑 Lua 组件
            </button>
            <div class="inspector-divider"></div>
            <div class="component-actions">
              <button @click="duplicate">复制组件</button
              ><button class="danger" @click="remove">删除</button>
            </div>
          </div>
          <div v-else class="inspector-content">
            <p v-if="current.component === 'agent.card'&&!controlBindingsLocked" class="small muted">上方选择 Agent 后自动接入，无需逐项绑定。</p>
            <button v-if="current.component === 'agent.card'" class="edit-script" :aria-expanded="agentAdvanced" @click="agentAdvanced = !agentAdvanced">
              {{ agentAdvanced ? '收起高级绑定' : '展开高级绑定' }}
            </button>
            <template v-if="current.component !== 'agent.card' || agentAdvanced">
            <p class="small muted">
              新组件自动使用默认绑定，也可选择其他数据源。
            </p>
            <button
              class="edit-script"
              @click="restoreBindings"
              :disabled="controlBindingsLocked||!Object.keys(defaultBindings(meta)).length"
            >
              使用默认绑定
            </button>
            <label v-for="(input, key) in meta?.inputs" class="property-row"
              ><span
                >{{ key }} <small>{{ input.unit || input.type }}</small></span
              ><select
                :value="current.bindings[key] || ''"
                :disabled="controlBindingsLocked"
                @change="
                  binding(
                    String(key),
                    ($event.target as HTMLSelectElement).value,
                  )
                "
              >
                <option :value="DEFAULT_BINDING" v-if="input.default_binding">
                  默认 · {{ input.default_binding }}
                </option>
                <option value="">未绑定</option>
                <option
                  v-for="s in sourceCatalog.filter(
                    (s) =>
                      s.type === input.type &&
                      (!input.unit || s.unit === input.unit),
                  )"
                  :value="s.key"
                >
                  {{ s.key }}
                </option></select
              ><small class="muted">{{
                bindingValue(String(key), input)
              }}</small></label
            >
            </template>
          </div>
        </template>
        <div v-else class="inspector-content">
          <div class="empty-selection">
            <span>⌖</span><strong>把想法放上画布</strong>
            <p>从左侧添加一个组件，<br />或者选择画布中的现有组件。</p>
          </div>
          <div class="inspector-divider"></div>
          <label class="property-row"
            ><span>项目名称</span
            ><input
              :value="scene?.name"
              @change="
                change(
                  () =>
                    (scene.name = ($event.target as HTMLInputElement).value),
                )
              " /></label
          ><label class="property-row"
            ><span>画布背景</span
            ><input
              type="color"
              :value="scene?.canvas.background"
              @input="
                change(
                  () =>
                    (scene.canvas.background = (
                      $event.target as HTMLInputElement
                    ).value),
                )
              " /></label
          ><label class="property-row"><span>Zen 配色搭配</span><select value="" @change="((id:string)=>{const p=zenThemePresets.find(p=>p.id===id);if(p)setProjectTheme(p.palette,p.style)})(($event.target as HTMLSelectElement).value)"><option value="" disabled>选择预设</option><option v-for="p in zenThemePresets" :value="p.id">{{p.name}}</option></select></label><label class="property-row"><span>渲染方向</span><select :value="scene?.canvas.rotation || 0" @change="change(() => rotateScene(scene, Number(($event.target as HTMLSelectElement).value)))"><option v-for="angle in [0,90,180,270]" :value="angle">{{angle}}°</option></select></label><a
            class="snapshot-link"
            href="/api/v1/snapshot"
            download="trofeo-preview.png"
            >↓ 导出 PNG 预览</a
          >
        </div>
        <div class="inspector-footer">
          画面由 Rust 原生渲染<br />Lua 定义组件 · TOML 保存布局
        </div>
      </aside>
    </div>
    <!-- [0.18.6] 像素模式退役，保留读取兼容，近期删除
    <dialog :open="!!gridConversion" class="conversion-dialog"><h3>确认逻辑网格换算</h3><p>确认后修改草稿，点击保存才保存项目。首次从进阶模式切换时，服务会先创建 pre-logical 备份。</p><p>{{gridChanges.length}} 个组件需要吸附，数据绑定保持原值。</p><table><thead><tr><th>组件</th><th>原位置 / 尺寸</th><th>换算后格坐标 / 跨度</th></tr></thead><tbody><tr v-for="r in gridChanges"><td>{{r.id}}</td><td>{{r.before.x}},{{r.before.y}} / {{r.before.width}}×{{r.before.height}}</td><td>{{r.after.cell.col}},{{r.after.cell.row}} / {{r.after.cell.columns}}×{{r.after.cell.rows}}</td></tr></tbody></table><button @click="gridConversion=null">取消</button><button class="primary" @click="acceptLogical">确认换算</button></dialog>
    -->
    <footer class="statusbar">
      <span
        ><i class="status-dot"></i
        >{{ connected ? "本地服务已连接" : "服务未连接"
        }}<span class="footer-divider">|</span
        >{{ state?.demo ? "模拟数据" : "实时数据" }}<span v-if="devMode" class="footer-divider">|</span><span v-if="devMode">开发模式 · 热更新</span></span
      ><span v-if="notice" class="toast">{{ notice }}</span
      ><span
        >{{ busy ? "正在同步…" : "草稿 r" + revision
        }}<span class="footer-divider">|</span>Trofeo Vision 9.16</span
      >
    </footer>
  </div>
</template>
