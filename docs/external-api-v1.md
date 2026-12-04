# Local external data API v1 · Trofeo Studio 0.15.0

A local script supplies typed data. Studio's existing bindings and Lua components display it. A successful receipt means accepted data, with no promise that the display is on or USB has transmitted a frame.

## Create and bind

1. In **第三方数据**, create an application (`demo`) and declare its fields, for example `message: string`, `progress: number` with unit `%`, `ready: boolean`, and `samples: array<number>`.
2. Save the one-time credential in an owner-only file. On Unix run `chmod 600 /path/to/demo-token`. The panel clears the credential on dismissal, close or page reload. Creation/rotation is the only way to obtain a full token.
3. Add **外部文字 / 外部数值 / 外部进度 / 外部状态** from the component library. Select a compatible field in its bindings, or use **绑定到所选组件** in the data panel. Save/apply the project using the existing controls. Each scene keeps its own bindings.
4. Give the local script its own credential file, app ID and local HTTP port. Never give it the Studio startup URL or management session credential.

Application IDs: 1–48 ASCII lower-case letters, digits or `-`, starting with a letter. Keys: 1–64 ASCII letters/digits/underscores in nonempty dot-separated segments. A declaration set must not collide with a generated metadata path: declaring both `device` and `device.status` is rejected. Bare `status` and a lone `device.status` are valid keys. `device.voltage` is valid; `device..voltage` is not.

## Typed requests

`PUT http://127.0.0.1:PORT/api/v1/external/values`, with `Authorization: Bearer <application-token>` and JSON:

```json
{"values":{"message":{"type":"string","value":"原创星港模拟：准备完成","ttl_ms":30000},"progress":{"type":"number","value":42},"ready":{"type":"boolean","value":false},"samples":{"type":"array","value":[1,-2,3.5]}}}
```

Body keys are bare declared keys, never another application's prefix. Each batch validates all fields before publishing any values. A batch replaces the specified fields together; omitted fields retain their own TTL. The declaration must match the request type; arrays have one declared scalar element type. Nested arrays/objects, null values, binary/image types and executable payload types are unsupported. Strings are inert text, at most 4096 Unicode characters; URL or data URI prefixes are rejected. Arrays have at most 256 elements. Numbers must be finite. Only number declarations support a unit (at most 32 characters).

TTL defaults to 30,000ms, with inclusive bounds 1,000–86,400,000ms. Reception uses Studio's local absolute clock. Clock changes affect absolute expiry, including after restart.

```json
{"accepted_at":1796160000000,"update_id":17,"app_id":"demo"}
```

`update_id` is a monotonic identifier for accepted data operations and is not guaranteed to be consecutive. Management and status transactions, other applications' transactions, and authenticated requests rejected after rate accounting can all leave gaps. A rejected batch does not change field values, `accepted_at`, or the application's `update_id`, but it can persist the rate-limit ledger. Accepted values persist in `DATA_DIR/external/state.json`; never edit this internal transport directly.

`GET /api/v1/external/status` returns only the credential owner's declarations and status. `DELETE /api/v1/external/values/message` clears that field, returning a receipt. GET/PUT/DELETE share a per-application token bucket: 10 requests/second, burst 20. Initial write limits are 64 declared fields and 64KiB per request. Invalid batches publish no data. Clients should respect 429 and `Retry-After`; no automatic retry is included in the examples.

Status fields include `source`, `received_at_ms`, `ttl_ms`, `value`, `last_value`, field `update_id`, application `accepted_at/update_id` and `consumed_update_id`. Consumption means that the renderer sampled that external snapshot; it is not a USB acknowledgement. The management UI can inspect every app. Third-party credentials can inspect only their own app.

| State | Binding value | Meaning |
|---|---|---|
| ok | Current typed value | Received and TTL remains valid |
| stale | null | TTL expired; last value stays visible only in debugging |
| unavailable | null | Never received, deleted, disabled, revoked or declaration changed |

Flat bindings include `external.demo.message` plus `.status`, `.source`, `.updated_at_ms`, `.ttl_ms`, `.unit`, `.update_id`. Lua receives the typed value as `c.data.value`, status as `c.status.value`, and source/time/unit as `c.sources.value`. Unbound generic components show waiting. External type mismatches fall back to unavailable, including binding a number input to an array. Existing internal-input mismatch diagnostics and Lua sandbox limits remain in force.

## CLI

```sh
trofeo-studio push --app demo --token-file /path/to/demo-token \
  --data-dir /path/to/studio-data \
  --binding external.demo.message --type string \
  --value '原创云帆试验：完成' --ttl 30

printf '%s' '{"values":{"progress":{"type":"number","value":42,"ttl_ms":30000}}}' |
  trofeo-studio push --app demo --token-file /path/to/demo-token \
    --data-dir /path/to/studio-data --stdin
```

For string single values, `--value` is literal text. Number/boolean/array single values use JSON. `--stdin` accepts the same full request as PUT and cannot be mixed with single-value flags. `push --help` gives the command contract. Tokens are never command-line arguments.

When HTTP is available, CLI uses that external endpoint and its own application credential. It reads only the local instance address for routing. When HTTP is closed (Simple mode), the process is stopped, or a stale instance refuses connection, CLI uses the same authenticated writer under an exclusive cross-process lock. A private temporary file, fsync and atomic rename publish a batch. An interrupted temp write preserves the previous snapshot. CLI never falls back after an HTTP response or ambiguous write/read failure: report the error and reconcile status before a manual retry. The renderer watches offline changes every 50ms; it samples once per ordinary render tick and adds no push-specific frames.

## Management and persistence

### Exclusive pet control (0.15.0 unreleased)

The management session alone may GET/PUT `/api/v1/external/pet-control`. This is a local runtime policy for every built-in `pet.dsh` and `agent.card` instance in preview and applied playback, across scenes. In **第三方数据 → 第三方独占控制**, select one enabled application and its declared string state field, optionally a boolean attention field, enable the mode and save the setting. No project save/apply is required.

PUT accepts a strict object:

```json
{"enabled":true,"app_id":"dsh","state_field":"state","attention_field":"attention"}
```

`enabled` is required. `app_id` and `state_field` must identify an enabled, unrevoked application's declared string field when enabling. `attention_field` is optional/null and, when supplied, must identify that same application's declared boolean field. Invalid configuration returns 422 without changing policy. `{"enabled":false}` exits the mode; a full disabled configuration may retain the source selection. Unknown keys are rejected. GET and successful PUT return those configuration fields plus `status` (ok/stale/unavailable), normalized `state`, `needs_attention`, `source`, and `updated_at_ms`. Only management authentication can read or change this policy; an active external credential receives 403 for either method.

The chosen application keeps using the existing PUT values, DELETE field, status and push CLI contracts, with its own credential, field permissions, batch validation, rate limits and TTL. For example:

```json
{"values":{"state":{"type":"string","value":"thinking","ttl_ms":30000},"attention":{"type":"boolean","value":false,"ttl_ms":30000}}}
```

Recognized states are `thinking`, `running`, `working`, `tool`, `tool_result`, `result`, `reviewing`, `waiting_approval`, `waiting_input`, `completed`, and `error`. `idle` and all other strings render neutral idle. Completed/error clips play once and then idle. A valid true attention field turns a recognized active state into waiting; attention has its own TTL and cannot revive an expired/unavailable state. The returned state reports the selected string after normalization; `needs_attention` reports the effective attention flag.

All original bindings, providers and pet Agent-response preferences remain stored but are ignored for these two component types during exclusivity. Their UI controls are disabled. Every Agent event, including running and needs_attention, is ignored by these instances; data from other applications also cannot take over. An unbound pet or one with Agent responses disabled still responds to the selected external source. Other component types retain their existing bindings and behavior.

With no current state, at the exact TTL boundary, on DELETE, declaration removal/type change, disable, revoke or credential rotation, the pet returns to the ordinary idle clip and stays exclusive. It does not resume Agent bindings or random work-like rest clips. Exiting exclusivity resumes the previously stored bindings and preferences immediately. Enabling also stops an already-playing random rest segment. This changes no scene, layout, Lua, assets, bindings, project revision, saved/applied snapshot, runtime mode, audio, display or USB settings.

Policy persists alongside the existing local registry in `external/state.json`, under the same file lock and atomic publication. Restart and offline CLI delivery preserve it, with absolute TTL semantics. Policy is excluded from project exports along with credentials and runtime values. A third-party push cannot change the mode or write any component, scene, layout or binding; extra push keys and undeclared fields are rejected as before.

### Application registry

The Studio management session alone may GET/POST `/api/v1/external/apps`. POST actions are `create`, `update`, `rotate`, `revoke`; `update` can rename, replace field declarations or enable/disable an app. Replacing a declaration's type/element type/unit clears its old value. Removing fields clears their values. Disable/revoke clears all app values immediately. Disable rejects the credential while disabled; re-enable restores an unrevoked credential. Revoke destroys the hash; a new credential requires rotation and enabling. Rotation invalidates the old credential and clears old values, keeping the current enabled setting.

The registry, credential hashes and runtime values are independent of project revision/save/apply. Project ZIPs contain scripts, resources, scenes and binding names; they contain neither the local registry nor credentials/current values. Importing a project grants no permissions: explicitly configure matching app/field declarations on the destination machine. Optional built-in scripts are added to the library without replacing custom scripts or inserting scene instances. Applied snapshots are not rewritten by this upgrade.

On Unix, `external/` is 0700 and files are 0600. Credentials are 256 random bits, stored only as SHA-256 hashes. No automatic payload/token logging is performed. A corrupt/unsupported state file is reported and not overwritten by a push; the last loaded valid snapshot can age out normally. Keep a local backup before manually repairing the isolated registry.

The server binds only 127.0.0.1 and enforces exact Host, same-origin Origin, and cross-site rejection. Cookies/management tokens cannot authenticate the external routes. External credentials cannot manage projects, scenes, save/apply/import, Lua, Hooks, runtime modes, display, blackout or USB. No CORS wildcard, external WS/SSE, component overrides, remote Lua or package installation is provided.

## Errors and examples

| HTTP | Meaning |
|---|---|
| 401 | Missing, wrong, disabled, rotated or revoked credential |
| 403 | Undeclared/cross-app field, management access, Host/Origin violation |
| 409 | Duplicate application ID |
| 413 | Body exceeds 64KiB |
| 422 | Invalid schema/type/TTL/value/declaration |
| 429 | Rate limit; `Retry-After: 1` |
| 500 | Local storage unavailable/corrupt or unsupported schema |

Versioned request schema: [external-push-v1.schema.json](external-push-v1.schema.json). Minimal clients: [curl](../examples/external_push.sh), [Python](../examples/external_push.py), [Node](../examples/external_push.mjs). All examples read a private credential file, build a 127.0.0.1 URL from a port, and use original simulated content. Their environment variables are `TROFEO_TOKEN_FILE` and `TROFEO_EXTERNAL_PORT`; these are paths/ports, not raw tokens.
