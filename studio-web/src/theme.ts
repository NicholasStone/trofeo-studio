import paletteData from '../../studio-assets/themes/palettes.json' with { type: 'json' };
export const palettes=paletteData;
export type Appearance='system'|'light'|'dark';
export type UiSettings={appearance:Appearance;light_palette:string;dark_palette:string};
export const defaultUi:UiSettings={appearance:'system',light_palette:'macos-light',dark_palette:'macos-dark'};
export function resolvePalette(ui:UiSettings,systemDark:boolean){
 const dark=ui.appearance==='system'?systemDark:ui.appearance==='dark';
 return palettes.find(p=>p.id===(dark?ui.dark_palette:ui.light_palette))!;
}
export function themeTokens(p:typeof palettes[number]){
 return {
  '--background':p.background,'--surface':p.card,'--surface-raised':`color-mix(in srgb, ${p.card} 92%, ${p.foreground})`,
  '--border':p.track,'--text':p.foreground,'--muted':p.muted,'--accent':p.accent,
  '--selected':`color-mix(in srgb, ${p.accent} 18%, ${p.background})`,
  '--on-accent':p.appearance==='dark'?p.background:p.card,
  '--red':p.red,'--yellow':p.yellow,'--green':p.green,
  '--overlay':`color-mix(in srgb, ${p.background} 86%, transparent)`,
  '--shadow':'rgb(0 0 0 / 0.3)','--grid':`color-mix(in srgb, ${p.accent} 10%, transparent)`,
 };
}
