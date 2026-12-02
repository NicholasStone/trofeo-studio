import { test } from "node:test";
import assert from "node:assert/strict";
import {
  defaultBindings,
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
