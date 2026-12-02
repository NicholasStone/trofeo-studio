import {test} from 'node:test';
import assert from 'node:assert/strict';
import {palettes,defaultUi,resolvePalette,themeTokens} from './src/theme.ts';
test('system appearance and explicit choices choose persistent per-mode palettes',()=>{
 assert.equal(resolvePalette(defaultUi,false).id,'macos-light');
 assert.equal(resolvePalette(defaultUi,true).id,'macos-dark');
 assert.equal(resolvePalette({...defaultUi,appearance:'light'},true).id,'macos-light');
 assert.equal(resolvePalette({...defaultUi,appearance:'dark',dark_palette:'dracula'},false).id,'dracula');
});
test('all offline palettes produce the same complete UI token table',()=>{
 assert.equal(palettes.length,16);
 const keys=Object.keys(themeTokens(palettes[0]));
 for(const p of palettes){const tokens=themeTokens(p);assert.deepEqual(Object.keys(tokens),keys);assert.equal(tokens['--text'],p.foreground);assert.equal(tokens['--background'],p.background);assert.ok(tokens['--selected'].includes(p.accent));}
});
