use super::{
    model::{color, default_sizes, valid_id, Instance, Scene, SizePreset, SizeVariant},
    project::Bundle,
};
use anyhow::{ensure, Context, Result};
use mlua::{Function, HookTriggers, Lua, LuaOptions, LuaSerdeExt, StdLib, Table, VmState};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Property {
    #[serde(rename = "type")]
    pub kind: String,
    pub default: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    #[serde(default)]
    pub options: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Input {
    #[serde(rename = "type")]
    pub kind: String,
    pub unit: Option<String>,
    #[serde(default)]
    pub default_binding: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Footprint {
    pub columns: u32,
    pub rows: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Descriptor {
    pub api_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub properties: BTreeMap<String, Property>,
    #[serde(default)]
    pub inputs: BTreeMap<String, Input>,
    #[serde(default)]
    pub animated: bool,
    // Explicit opt-in keeps copied pre-0.18 pet scripts on their old material clock.
    #[serde(default)]
    pub pet_native_timing: bool,
    #[serde(default = "default_sizes")]
    pub sizes: BTreeMap<SizeVariant, SizePreset>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub footprints: BTreeMap<SizeVariant, Footprint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_size: Option<SizePreset>,
    #[serde(default)]
    pub default_background: Option<String>,
    #[serde(default)]
    pub file: String,
}

pub struct Widget {
    lua: Lua,
    render: Function,
    update: Option<Function>,
    state: Table,
    budget: Rc<Cell<u64>>,
    pub descriptor: Descriptor,
    pub instance: Instance,
    pet: Option<super::pet::Manifest>,
    pet_crop: Option<BTreeMap<String, [u32; 4]>>,
    active: Cell<bool>,
    pub theme: Option<super::theme::Palette>,
}
fn load(source: &str, file: &str) -> Result<(Lua, Table, Rc<Cell<u64>>)> {
    let lua = Lua::new_with(
        StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8,
        LuaOptions::default(),
    )?;
    lua.set_memory_limit(4 * 1024 * 1024)?;
    for key in [
        "dofile",
        "loadfile",
        "load",
        "pcall",
        "xpcall",
        "collectgarbage",
        "require",
    ] {
        lua.globals().set(key, mlua::Value::Nil)?;
    }
    let budget = Rc::new(Cell::new(0u64));
    let b = budget.clone();
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(1000),
        move |_, _| {
            b.set(b.get() + 1000);
            if b.get() > 300_000 {
                return Err(mlua::Error::RuntimeError(
                    "Lua instruction budget exceeded".into(),
                ));
            }
            Ok(VmState::Continue)
        },
    )?;
    let module: Table = lua
        .load(super::pet::component_source(source))
        .set_name(format!("@components/{file}"))
        .eval()
        .with_context(|| format!("components/{file}"))?;
    Ok((lua, module, budget))
}
pub fn descriptors(bundle: &Bundle) -> Result<BTreeMap<String, Descriptor>> {
    let mut out = BTreeMap::new();
    // Built-in library availability must not rewrite a project merely opened in the editor.
    // A project-owned component with this id keeps its source and wins over the library.
    for (file, source) in bundle.scripts.iter().map(|(f,s)| (f.as_str(),s.as_str()))
        .chain(std::iter::once((super::usage::LIBRARY_FILE, super::usage::LUA))) {
        if file == super::usage::LIBRARY_FILE && out.contains_key("usage.subscription") { continue; }
        let (lua, module, _) = load(source, file)?;
        let meta = lua.create_table()?;
        for key in [
            "api_version",
            "id",
            "name",
            "properties",
            "inputs",
            "animated",
            "pet_native_timing",
            "sizes",
            "footprints",
            "default_background",
        ] {
            meta.set(key, module.get::<mlua::Value>(key)?)?;
        }
        let mut d: Descriptor = lua.from_value(mlua::Value::Table(meta))?;
        d.file = file.into();
        // Footprints belong to the built-in id, not its rendering source. Inject
        // here so old projects' copied Lua works without upgrades or migrations.
        if let Some((_, cells)) = super::footprints::BUILTIN.iter().find(|(id, _)| *id == d.id) {
            d.footprints = [SizeVariant::Nano, SizeVariant::Mini, SizeVariant::Normal, SizeVariant::Large]
                .into_iter().zip(cells).filter(|(_, (columns, _))| *columns > 0)
                .map(|(v, &(columns, rows))| (v, Footprint { columns, rows })).collect();
        }
        ensure!(d.footprints.values().all(|f| (1..=48).contains(&f.columns) && (1..=12).contains(&f.rows)),
            "Footprints must fit the 48×12 anchor grid: {file}");
        // Upgrade only the in-memory default exposed to new instances. Existing
        // explicit selections and project Lua/source stay byte-for-byte unchanged.
        if d.id == "pet.dsh" {
            // Presets/minimum apply to new edits, including copied old Lua.
            // Keep SizeVariant::Nano itself for legacy rendering and other widgets.
            d.sizes.remove(&SizeVariant::Nano);
            d.sizes.insert(SizeVariant::Mini, SizePreset { width: super::pet::MINIMUM_SIZE[0], height: super::pet::MINIMUM_SIZE[1] });
            d.minimum_size = Some(SizePreset { width: super::pet::MINIMUM_SIZE[0], height: super::pet::MINIMUM_SIZE[1] });
            if let Some(p) = d.properties.get_mut("pet") {
                if p.kind == "pet" && p.default == "" { p.default = json!("dsh"); }
            }
        }
        for (name, input) in &mut d.inputs {
            if input.default_binding.is_none() {
                input.default_binding = builtin_binding(&d.id, name)
                    .filter(|key| binding_compatible(input, key))
                    .map(str::to_string);
            }
            if let Some(key) = &input.default_binding {
                ensure!(
                    !key.is_empty() && key.len() <= 256 && key != "@default",
                    "Invalid default binding: {}.{name}",
                    d.id
                );
                ensure!(
                    binding_compatible(input, key),
                    "Default binding type mismatch: {}.{name}",
                    d.id
                );
            }
        }
        if let Some(bg) = &d.default_background {
            color(bg)?;
        }
        ensure!(
            d.sizes.len() == (if d.id == "pet.dsh" { 3 } else { 4 })
                && d.sizes.values().all(|p| p.width >= 10
                    && p.height >= 10
                    && p.width <= 4096
                    && p.height <= 4096),
            "Valid component size presets required: {file}"
        );
        ensure!(
            d.api_version == 1 && valid_id(&d.id),
            "Invalid component descriptor: {file}"
        );
        ensure!(
            !out.contains_key(&d.id),
            "Duplicate component type: {}",
            d.id
        );
        let _: Function = module.get("render")?;
        for (k, p) in &d.properties {
            validate_property(k, &p.default, p)?;
        }
        out.insert(d.id.clone(), d);
    }
    Ok(out)
}
fn binding_compatible(input: &Input, key: &str) -> bool {
    let catalog = super::data::sources();
    catalog
        .as_array()
        .and_then(|a| a.iter().find(|s| s["key"] == key))
        .map(|source| {
            source["type"] == input.kind
                && input
                    .unit
                    .as_ref()
                    .map(|u| source["unit"] == u.as_str())
                    .unwrap_or(true)
        })
        .unwrap_or(true)
}
fn builtin_binding(component: &str, input: &str) -> Option<&'static str> {
    Some(match (component, input) {
        ("cpu.card", "usage") => "system.cpu.usage_percent",
        ("cpu.card", "cores") => "system.cpu.cores",
        ("memory.card", "percent") => "system.memory.percent",
        ("memory.card", "used") => "system.memory.used_gb",
        ("memory.card", "total") => "system.memory.total_gb",
        ("clock.card", "time") => "clock.time",
        ("clock.card", "date") => "clock.date",
        ("clock.card", "seconds") => "clock.seconds",
        ("audio.spectrum", "bars") => "audio.spectrum",
        ("agent.card", "status") => "agents.kimi.status",
        ("agent.card", "detail") => "agents.kimi.detail",
        ("agent.card", "stats") => "agents.kimi.stats",
        ("agent.card", "agents") => "agents.snapshots",
        _ => return None,
    })
}
fn validate_property(k: &str, v: &Value, p: &Property) -> Result<()> {
    let ok = match p.kind.as_str() {
        // Text properties use the same bounded string contract as existing string properties.
        "string" | "text" | "color" | "asset" | "pet" | "enum" => {
            v.as_str().map(|s| s.len() <= 4096).unwrap_or(false)
        }
        "number" => v
            .as_f64()
            .map(|n| {
                n.is_finite()
                    && p.min.map(|m| n >= m).unwrap_or(true)
                    && p.max.map(|m| n <= m).unwrap_or(true)
            })
            .unwrap_or(false),
        "boolean" => v.is_boolean(),
        _ => false,
    };
    ensure!(ok, "Invalid property: {k} ({})", p.kind);
    if p.kind == "color" {
        super::model::color(v.as_str().unwrap())?;
    }
    if p.kind == "enum" {
        ensure!(
            p.options.iter().any(|s| Some(s.as_str()) == v.as_str()),
            "Invalid enum {k}"
        );
    }
    Ok(())
}
impl Widget {
    fn new(source: &str, d: Descriptor, mut instance: Instance) -> Result<Self> {
        for (k, v) in &instance.props {
            let p = d
                .properties
                .get(k)
                .with_context(|| format!("Unknown property {k} on {}", d.id))?;
            validate_property(k, v, p)?;
        }
        for (k, p) in &d.properties {
            instance
                .props
                .entry(k.clone())
                .or_insert_with(|| p.default.clone());
        }
        for k in instance.bindings.keys() {
            ensure!(d.inputs.contains_key(k), "Unknown input {k} on {}", d.id);
        }
        let (lua, module, budget) = load(source, &d.file)?;
        let render = module.get("render")?;
        let update = module.get::<Option<Function>>("update")?;
        let state = lua.create_table()?;
        state.set("rng", rand::random_range(1u32..2_147_483_647))?;
        if let Some(init) = module.get::<Option<Function>>("init")? {
            let props = lua.to_value(&instance.props)?;
            init.call::<()>((state.clone(), props))?;
        }
        Ok(Self {
            pet: None,
            pet_crop: None,
            active: Cell::new(d.animated),
            theme: None,
            lua,
            render,
            update,
            state,
            budget,
            descriptor: d,
            instance,
        })
    }
    pub fn nodes(
        &self,
        values: &BTreeMap<String, Value>,
        elapsed: f64,
        dt: f64,
    ) -> Result<Vec<Value>> {
        self.budget.set(0);
        let mut data = BTreeMap::new();
        let mut statuses = BTreeMap::new();
        let mut sources = BTreeMap::new();
        let pet_control = values.get("studio.pet_control");
        let exclusive = matches!(self.descriptor.id.as_str(), "pet.dsh" | "agent.card")
            && pet_control.is_some_and(|control| control["enabled"] == true);
        for (name, path) in &self.instance.bindings {
            if exclusive { continue; }
            let input = &self.descriptor.inputs[name];
            let pet_source;
            // 仅 Agent 输入跟随所选 provider；媒体保留声明的默认绑定，
            // 避免误读 agents.<provider>.media_state。
            let source = if self.descriptor.id == "pet.dsh" && path == "@default"
                && matches!(name.as_str(), "state" | "needs_attention") {
                pet_source = format!("agents.{}.{}", self.instance.props["provider"].as_str().unwrap(), name);
                pet_source.as_str()
            } else if path == "@default" {
                input.default_binding.as_deref().unwrap_or("")
            } else {
                path.as_str()
            };
            let mut value = values.get(source).cloned().unwrap_or(Value::Null);
            let mut status=values.get(&format!("{source}.status")).and_then(Value::as_str).unwrap_or(if value.is_null(){"unavailable"}else{"ok"});
            if !value.is_null() {
                let input = &self.descriptor.inputs[name];
                let compatible = match input.kind.as_str() {
                    "number" => value.is_number(),
                    "string" => value.is_string(),
                    "image" => value.is_string(),
                    "array" => value.is_array(),
                    "boolean" => value.is_boolean(),
                    _ => false,
                };
                if source.starts_with("external.") && !compatible {value=Value::Null;status="unavailable";} else {
                    ensure!(compatible,"Input type mismatch: {}.{name}",self.instance.id);
                }
            }
            statuses.insert(name.as_str(),status);
            sources.insert(name.as_str(),json!({"source":values.get(&format!("{source}.source")),"updated_at_ms":values.get(&format!("{source}.updated_at_ms")),"unit":values.get(&format!("{source}.unit"))}));
            data.insert(name.as_str(), value);
        }
        let mut props = self.instance.props.clone();
        if exclusive {
            let control = pet_control.unwrap();
            if self.descriptor.id == "pet.dsh" {
                data.insert("state", control["state"].clone());
                data.insert("needs_attention", control["needs_attention"].clone());
                props.insert("react_to_agents".into(), json!(true));
            } else {
                let state = if control["needs_attention"] == true { "waiting_approval" }
                    else { control["state"].as_str().unwrap() };
                let status = format!("第三方 · {state}");
                data.insert("agents", json!([{"name":"第三方","provider":"external","state":state,
                    "status":status,"detail":"第三方独占控制","stats":"","project":"","activity":"","tool":"",
                    "source":control["source"],"updated_at":control["updated_at_ms"],"needs_attention":control["needs_attention"]}]));
                data.insert("status", json!(status));
                data.insert("detail", json!("第三方独占控制"));
                data.insert("stats", json!(""));
                props.insert("provider".into(), json!("自动"));
            }
            for name in data.keys() {
                statuses.insert(*name, control["status"].as_str().unwrap());
                sources.insert(*name, json!({"source":control["source"],"updated_at_ms":control["updated_at_ms"]}));
            }
        }
        if let Some(p) = &self.theme {
            for (key, value) in &mut props {
                if self.descriptor.properties[key].kind == "color" {
                    let mapped = match key.as_str() {
                        "accent" => {
                            if matches!(self.descriptor.id.as_str(), "clock.card" | "basic.text") {
                                p.foreground.clone()
                            } else {
                                p.accent.clone()
                            }
                        }
                        "dial" => p.track.clone(),
                        "hand" => p.foreground.clone(),
                        _ => super::theme::remap_color(value.as_str().unwrap(), p),
                    };
                    *value = json!(mapped);
                }
            }
        }
        let ctx=match self.lua.to_value_with(&json!({"props":props,"pet":self.pet,"pet_crop":self.pet_crop,"pet_control":pet_control,"theme":self.theme,"variant":self.instance.variant.unwrap_or_else(|| SizeVariant::infer(self.instance.width,self.instance.height)),"style":{"background":self.instance.background.as_ref().or(self.descriptor.default_background.as_ref()),"opacity":self.instance.opacity},"data":data,"status":statuses,"sources":sources,"size":{"width":self.instance.width,"height":self.instance.height},"time":{"elapsed":elapsed,"animation_elapsed":values.get("studio.animation_elapsed").and_then(Value::as_f64).unwrap_or(elapsed),"dt":dt}}),mlua::SerializeOptions::new().serialize_none_to_null(false).serialize_unit_to_null(false))?{mlua::Value::Table(t)=>t,_=>unreachable!()};
        ctx.set("state", self.state.clone())?;
        if let Some(f) = &self.update {
            f.call::<()>(ctx.clone())?;
        }
        let nodes: Table = self
            .render
            .call(ctx)
            .with_context(|| format!("{} ({})", self.instance.id, self.descriptor.file))?;
        if self.descriptor.id == "pet.dsh" {
            // New scripts distinguish animation demand from Agent/status activity.
            // Missing signal retains the exact old copied-script scheduling contract.
            self.active.set(self.state.get::<Option<bool>>("animation_active")?
                .unwrap_or(self.state.get::<bool>("active")?));
        }
        ensure!(nodes.raw_len() <= 2048, "Component node limit exceeded");
        let mut out = Vec::new();
        for v in nodes.sequence_values::<mlua::Value>() {
            out.push(self.lua.from_value(v?)?);
        }
        if let Some(p) = &self.theme {
            super::theme::style_nodes(&mut out, p);
        }
        Ok(out)
    }
}
pub struct SceneVm {
    pub scene: Scene,
    pub widgets: Vec<Widget>,
    pub metadata: BTreeMap<String, Descriptor>,
}
impl SceneVm {
    /// Loading/previewing has no edit minimum: old nano instances retain their
    /// original variant, pixels and Bundle bytes. Editors call this before replace.
    pub fn validate_edit_sizes(previous: Option<&Scene>, edited: &Scene) -> Result<()> {
        for c in edited.components.iter().filter(|c| c.component == "pet.dsh") {
            if c.width < super::pet::MINIMUM_SIZE[0] as f32 || c.height < super::pet::MINIMUM_SIZE[1] as f32 || c.variant == Some(SizeVariant::Nano) {
                ensure!(previous.is_some_and(|s| s.components.iter().any(|old| {
                    let mut other_fields=old.clone();other_fields.props=c.props.clone();
                    // Browser JSON roundtrips 1.0 as 1. Lua properties are numbers,
                    // so that representation change must not migrate an old nano.
                    other_fields == *c && old.props.len()==c.props.len() && old.props.iter().all(|(k,v)| match (v,c.props.get(k)) {
                        (Value::Number(a),Some(Value::Number(b))) => a.as_f64()==b.as_f64(),
                        (_,value) => value==Some(v),
                    })
                })),
                    "宠物最小为 mini（160×80）；旧 nano 仅保留渲染，编辑请先选择 mini 或更大档位");
            }
        }
        Ok(())
    }
    pub fn new(bundle: &Bundle) -> Result<Self> {
        bundle.validate_size()?;
        let scene = Scene::parse(&bundle.source)?;
        let metadata = descriptors(bundle)?;
        let pets = super::pet::manifests(bundle)?;
        let mut pet_crops = BTreeMap::new();
        let mut widgets = Vec::new();
        for i in &scene.components {
            let d = metadata
                .get(&i.component)
                .with_context(|| format!("Unknown component: {}", i.component))?
                .clone();
            let source = if d.file == super::usage::LIBRARY_FILE { super::usage::LUA } else { &bundle.scripts[&d.file] };
            let mut instance = i.clone();
            if scene.canvas.grid.mode == super::model::GridMode::Logical
                && instance.variant.is_none()
            {
                let cell = instance.cell.as_ref().unwrap();
                instance.variant = Some(SizeVariant::infer(
                    cell.columns as f32 * scene.canvas.width as f32
                        / scene.canvas.grid.columns as f32,
                    cell.rows as f32 * scene.canvas.height as f32 / scene.canvas.grid.rows as f32,
                ));
            }
            let mut widget = Widget::new(source, d, instance)?;
            if widget.descriptor.id == "pet.dsh" {
                widget.pet = widget.instance.props.get("pet").and_then(Value::as_str)
                    .and_then(|id| super::pet::resolve_for_script(id, &pets, widget.descriptor.pet_native_timing));
                if let Some(m) = &widget.pet {
                    if !pet_crops.contains_key(&m.id) {
                        pet_crops.insert(m.id.clone(), super::pet::subject_crops(m, bundle)?);
                    }
                    widget.pet_crop = Some(pet_crops[&m.id].clone());
                }
            }
            if let Some(selection) = &scene.theme {
                widget.theme = Some(super::theme::widget_palette(selection));
            }
            widgets.push(widget);
        }
        Ok(Self {
            scene,
            widgets,
            metadata,
        })
    }
    pub fn uses_media(&self) -> bool {
        self.uses_source("media.")
    }
    pub fn uses_lyrics(&self) -> bool {
        self.uses_source("media.lyrics")
    }
    pub(crate) fn uses_source(&self, prefix: &str) -> bool {
        self.widgets.iter().any(|w| {
            w.instance.visible
                && w.instance.bindings.iter().any(|(name, value)| {
                    value.starts_with(prefix)
                        || (value == "@default"
                            && w.descriptor
                                .inputs
                                .get(name)
                                .and_then(|i| i.default_binding.as_deref())
                                .map(|v| v.starts_with(prefix))
                                .unwrap_or(false))
                })
        })
    }
    pub fn usage_requests(&self) -> Vec<super::usage::Query> {
        self.widgets.iter().filter(|w| w.instance.visible && w.descriptor.id == "usage.subscription"
            && w.instance.props.get("enabled") == Some(&json!(true))
            && w.instance.bindings.get("providers").is_some_and(|p| p == "usage.providers" || p == "@default" && w.descriptor.inputs.get("providers").and_then(|i| i.default_binding.as_deref()) == Some("usage.providers")))
            .filter_map(|w| super::usage::Query::from_props(&w.instance.props)).collect()
    }
    pub fn weather_requests(&self) -> Vec<super::weather::Query> {
        self.widgets
            .iter()
            .filter(|w| {
                w.instance.visible
                    && w.instance.bindings.iter().any(|(name, path)| {
                        path == "weather.locations"
                            || (path == "@default"
                                && w.descriptor
                                    .inputs
                                    .get(name)
                                    .and_then(|i| i.default_binding.as_deref())
                                    == Some("weather.locations"))
                    })
            })
            .map(|w| super::weather::Query {
                use_device_location: w
                    .instance
                    .props
                    .get("use_device_location")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                city: w
                    .instance
                    .props
                    .get("city")
                    .and_then(Value::as_str)
                    .unwrap_or("上海")
                    .trim()
                    .to_string(),
                provider: w
                    .instance
                    .props
                    .get("provider")
                    .and_then(Value::as_str)
                    .and_then(super::weather::Provider::from_label)
                    .unwrap_or_default(),
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .take(8)
            .collect()
    }
    pub fn animated(&self) -> bool {
        self.widgets
            .iter()
            .any(|w| w.instance.visible && w.active.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_runaway_load_and_script_filesystem_access() {
        assert!(load("while true do end", "bad.lua").is_err());
        assert!(load("return io.open('/etc/passwd')", "bad.lua").is_err());
    }
    #[test]
    fn default_bindings_are_opt_in_and_manual_overrides_work() {
        let mut b = Bundle::zen();
        let mut s = Scene::parse(&b.source).unwrap();
        s.components.truncate(1);
        s.components[0].component = "probe".into();
        s.components[0].props.clear();
        s.components[0].bindings.clear();
        b.scripts.clear();
        b.scripts.insert("probe.lua".into(),r#"return {api_version=1,id="probe",name="probe",inputs={value={type="string",default_binding="clock.time"}},render=function(c) return {{type="text",text=c.data.value or "missing"}} end}"#.into());
        let data = BTreeMap::from([
            ("clock.time".into(), json!("12:34")),
            ("clock.date".into(), json!("DATE")),
        ]);
        for (binding, expected) in [
            (None, "missing"),
            (Some("@default"), "12:34"),
            (Some("clock.date"), "DATE"),
            (Some(""), "missing"),
        ] {
            s.components[0].bindings.clear();
            if let Some(value) = binding {
                s.components[0]
                    .bindings
                    .insert("value".into(), value.into());
            }
            b.source = toml::to_string(&s).unwrap();
            let vm = SceneVm::new(&b).unwrap();
            assert_eq!(
                vm.widgets[0].nodes(&data, 0., 0.1).unwrap()[0]["text"],
                expected
            );
        }
        b.scripts.get_mut("probe.lua").unwrap().push_str(" ");
        let bad = b.scripts["probe.lua"].replace("type=\"string\"", "type=\"number\"");
        b.scripts.insert("probe.lua".into(), bad);
        assert!(descriptors(&b).is_err());
    }
    #[test]
    fn older_builtin_scripts_offer_recommended_defaults_without_rewriting_them() {
        let mut b = Bundle::zen();
        let original = b.scripts["cpu.lua"].clone();
        b.scripts.insert(
            "cpu.lua".into(),
            original
                .replace("default_binding=\"system.cpu.usage_percent\",", "")
                .replace("default_binding=\"system.cpu.cores\",", ""),
        );
        let d = descriptors(&b).unwrap();
        assert_eq!(
            d["cpu.card"].inputs["usage"].default_binding.as_deref(),
            Some("system.cpu.usage_percent")
        );
        b.scripts.insert(
            "cpu.lua".into(),
            b.scripts["cpu.lua"].replace("usage={type=\"number\"", "usage={type=\"string\""),
        );
        assert!(descriptors(&b).unwrap()["cpu.card"].inputs["usage"]
            .default_binding
            .is_none());
    }
    #[test]
    fn logical_gutters_preserve_automatic_information_tiers() {
        let vm = SceneVm::new(&Bundle::zen()).unwrap();
        let cpu = vm
            .widgets
            .iter()
            .find(|w| w.instance.component == "cpu.card")
            .unwrap();
        assert!(cpu.instance.width < 400.);
        assert_eq!(cpu.instance.variant, Some(SizeVariant::Large));
        let memory = vm
            .widgets
            .iter()
            .find(|w| w.instance.component == "memory.card")
            .unwrap();
        assert!(memory.instance.width < 240.);
        assert_eq!(memory.instance.variant, Some(SizeVariant::Normal));
        assert!(memory
            .nodes(&BTreeMap::new(), 0., 0.)
            .unwrap()
            .iter()
            .any(|node| node["type"] == "ring"));
        assert!(vm.scene.components.iter().all(|c| c.variant.is_none()));
    }
    #[test]
    fn independent_instances_and_valid_default_project() {
        let mut bundle = Bundle::zen();
        let mut scene = Scene::parse(&bundle.source).unwrap();
        let mut copy = scene.components[0].clone();
        copy.id = "other-cpu".into();
        scene.components.push(copy);
        bundle.source = toml::to_string_pretty(&scene).unwrap();
        let vm = SceneVm::new(&bundle).unwrap();
        assert_eq!(vm.widgets.len(), scene.components.len());
        for w in vm.widgets {
            assert!(w.nodes(&BTreeMap::new(), 0., 0.1).is_ok());
        }
    }
}
