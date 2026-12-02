export const DEFAULT_BINDING = "@default";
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
