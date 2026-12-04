import { test } from "node:test";
import assert from "node:assert/strict";
import {
  defaultBindings, petBindings,
  bindingSource,
  DEFAULT_BINDING,
} from "./src/bindings.ts";
test("new components opt in to declared defaults only", () => {
  const meta = {
    inputs: {
      usage: { default_binding: "system.cpu.usage_percent" },
      other: { default_binding: null },
    },
  };
  assert.deepEqual(defaultBindings(meta), { usage: DEFAULT_BINDING });
  assert.deepEqual(defaultBindings({}), {});
});
test("default, manual and unbound inputs have distinct meanings", () => {
  const input = { default_binding: "system.cpu.usage_percent" };
  assert.equal(
    bindingSource(DEFAULT_BINDING, input),
    "system.cpu.usage_percent",
  );
  assert.equal(
    bindingSource("system.memory.percent", input),
    "system.memory.percent",
  );
  assert.equal(bindingSource(undefined, input), "");
  assert.equal(bindingSource("", input), "");
  assert.equal(bindingSource(DEFAULT_BINDING, {}), "");
});

test("pet defaults resolve any, provider changes preserve manual and unbound choices", () => {
  const meta = { properties: {provider: {default: "any"}}, inputs: {state: {type:"string",default_binding:"agents.any.state"}, needs_attention:{type:"boolean",default_binding:"agents.any.needs_attention"}} };
  const original=structuredClone(meta);
  for (const provider of [undefined,"any","dsh","codex","kimi","claude","cursor"]) {
    const resolved=petBindings(meta,provider?{provider}:{});
    assert.equal(bindingSource(DEFAULT_BINDING,resolved.inputs.state),`agents.${provider??"any"}.state`);
    assert.equal(bindingSource("agents.kimi.state",resolved.inputs.state),"agents.kimi.state");
    assert.equal(bindingSource("",resolved.inputs.state),"");
    assert.deepEqual(defaultBindings(resolved),{state:DEFAULT_BINDING,needs_attention:DEFAULT_BINDING});
  }
  assert.deepEqual(meta,original);
});

test("宠物音乐默认来源独立于 Agent，保留手动绑定与未绑定输入", () => {
  const meta = { properties: {provider: {default: "any"}}, inputs: {
    state: {type:"string",default_binding:"agents.any.state"},
    needs_attention: {type:"boolean",default_binding:"agents.any.needs_attention"},
    media_state: {type:"string",default_binding:"media.state"},
    custom: {type:"string"},
  }};
  const original = structuredClone(meta);
  for (const provider of [undefined,"any","dsh","codex","kimi","claude","cursor"]) {
    const resolved = petBindings(meta, provider ? {provider} : {});
    assert.equal(bindingSource(DEFAULT_BINDING, resolved.inputs.media_state), "media.state");
    assert.equal(bindingSource("manual.music", resolved.inputs.media_state), "manual.music");
    assert.equal(bindingSource(undefined, resolved.inputs.media_state), "");
    assert.equal(bindingSource(DEFAULT_BINDING, resolved.inputs.custom), "");
    assert.deepEqual(defaultBindings(resolved), {
      state: DEFAULT_BINDING, needs_attention: DEFAULT_BINDING, media_state: DEFAULT_BINDING,
    });
  }
  assert.deepEqual(meta, original);
});
