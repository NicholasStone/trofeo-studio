export const DEFAULT_BINDING = "@default";
export function petBindings<T extends { inputs: Record<string, any>; properties: Record<string, any> }>(meta: T, props: Record<string, any>): T {
  const provider = props.provider ?? meta.properties.provider.default;
  // 媒体等非 Agent 输入保留自身默认来源，与 VM 的 provider 规则一致。
  return { ...meta, inputs: Object.fromEntries(Object.entries(meta.inputs).map(([key, input]) => [key,
    key === "state" || key === "needs_attention" ? { ...input, default_binding: `agents.${provider}.${key}` } : input,
  ])) };
}
export function defaultBindings(meta: any): Record<string, string> {
  return Object.fromEntries(
    Object.entries(meta?.inputs || {})
      .filter(([, input]: any) => !!input.default_binding)
      .map(([key]) => [key, DEFAULT_BINDING]),
  );
}
export function bindingSource(value: string | undefined, input: any): string {
  return value === DEFAULT_BINDING ? input?.default_binding || "" : value || "";
}
