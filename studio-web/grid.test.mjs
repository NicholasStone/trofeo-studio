import { test } from "node:test";
import assert from "node:assert/strict";
import { normalize, place, inferVariant, presets, componentVariants, componentPreset, componentEditError } from "./src/grid.ts";
const scene = {
  canvas: { width: 1920, height: 462, grid: { enabled: true, size: 20 } },
  components: [],
};
test("snap position and size; clamp the last partial canvas row", () => {
  const r = normalize({ x: 1909, y: 451, width: 73, height: 39 }, scene);
  assert.deepEqual(r, { x: 1840, y: 420, width: 80, height: 40 });
});
test("presets fit every available grid", () => {
  for (const size of [10, 20, 40])
    for (const p of Object.values(presets)) {
      const r = { x: 0, y: 0, ...p };
      assert.deepEqual(
        normalize(
          { ...r },
          {
            ...scene,
            canvas: { ...scene.canvas, grid: { enabled: true, size } },
          },
        ),
        r,
      );
    }
});
test("place in first free cells while allowing explicit overlaps", () => {
  const s = {
    ...scene,
    components: [{ x: 0, y: 0, width: 80, height: 40, visible: true }],
  };
  assert.deepEqual(place({ x: 0, y: 0, width: 80, height: 40 }, s), {
    x: 80,
    y: 0,
    width: 80,
    height: 40,
  });
  assert.deepEqual(normalize({ x: 0, y: 0, width: 80, height: 40 }, s), {
    x: 0,
    y: 0,
    width: 80,
    height: 40,
  });
});
test("density follows short dimension", () => {
  assert.equal(inferVariant(800, 40), "nano");
  assert.equal(inferVariant(160, 80), "mini");
  assert.equal(inferVariant(320, 160), "normal");
  assert.equal(inferVariant(480, 320), "large");
});

// [0.18.6] 像素模式退役，保留读取兼容，近期删除
// test("medium and large density presets are visibly coarser", async () => {
//   const { densities, gridMetrics } = await import("./src/grid.ts");
//   assert.deepEqual(
//     densities.map((d) => d.size),
//     [20, 40, 80],
//   );
//   assert.deepEqual(
//     densities.map(
//       (d) =>
//         gridMetrics({
//           ...scene,
//           canvas: {
//             ...scene.canvas,
//             grid: { enabled: true, size: d.size, gap: 0 },
//           },
//         }).rows,
//     ),
//     [23, 11, 5],
//   );
// });
test("gutter participates in both cell spans and free placement", () => {
  const s = {
    canvas: { ...scene.canvas, grid: { enabled: true, size: 80, gap: 12 } },
    components: [{ x: 0, y: 0, width: 172, height: 80, visible: true }],
  };
  const r = normalize({ x: 1830, y: 440, width: 500, height: 100 }, s);
  assert.deepEqual(r, { x: 1380, y: 368, width: 540, height: 80 });
  assert.deepEqual(place({ x: 0, y: 0, width: 160, height: 80 }, s), {
    x: 184,
    y: 0,
    width: 172,
    height: 80,
  });
});
test("resize snaps the far edge before the gutter", async () => {
  const { snapBounds } = await import("./src/grid.ts");
  const s = {
    ...scene,
    canvas: { ...scene.canvas, grid: { enabled: true, size: 80, gap: 12 } },
  };
  assert.deepEqual(snapBounds({ x: 183, y: 91, width: 173, height: 81 }, s), {
    x: 184,
    y: 92,
    width: 172,
    height: 80,
  });
  assert.equal(
    snapBounds({ x: 1840, y: 368, width: 172, height: 80 }, s),
    null,
  );
});
test("custom cells and gutters are idempotent and stay inside canvas", async () => {
  const { gridMetrics, gridSpan } = await import("./src/grid.ts");
  for (const size of [8, 20, 37, 80, 160, 256])
    for (const gap of [0, 6, 64]) {
      const s = {
        ...scene,
        canvas: { ...scene.canvas, grid: { enabled: true, size, gap } },
      };
      for (const geometry of [
        { x: -25, y: -2, width: 1, height: 2 },
        { x: 1919, y: 461, width: 513, height: 167 },
        { x: 93, y: 28, width: 320, height: 160 },
      ]) {
        const r = normalize({ ...geometry }, s),
          m = gridMetrics(s);
        assert.deepEqual(normalize({ ...r }, s), r);
        assert.ok(
          r.x >= 0 &&
            r.y >= 0 &&
            r.x + r.width <= m.width &&
            r.y + r.height <= m.height,
        );
        assert.equal(r.x % m.step, 0);
        assert.equal(r.y % m.step, 0);
        assert.equal((r.width + gap) % m.step, 0);
        assert.equal((r.height + gap) % m.step, 0);
        assert.ok(gridSpan(r.width, s) >= 1 && gridSpan(r.height, s) >= 1);
      }
    }
});

test("fitted grid covers the entire 1920x462 canvas with rectangular cells", async () => {
  const { gridMetrics } = await import("./src/grid.ts");
  const s = {
    ...scene,
    canvas: {
      ...scene.canvas,
      grid: { enabled: true, size: 80, gap: 0, fit: true },
    },
  };
  const m = gridMetrics(s);
  assert.deepEqual(
    [m.columns, m.rows, m.cellWidth, m.cellHeight],
    [24, 6, 80, 77],
  );
  assert.deepEqual(normalize({ x: 1919, y: 461, width: 80, height: 80 }, s), {
    x: 1840,
    y: 385,
    width: 80,
    height: 77,
  });
  for (const size of [8, 20, 37, 40, 80, 160, 256])
    for (const gap of [0, 6, 8, 64]) {
      s.canvas.grid = { enabled: true, size, gap, fit: true };
      const whole = normalize({ x: 0, y: 0, width: 1920, height: 462 }, s);
      assert.deepEqual(whole, { x: 0, y: 0, width: 1920, height: 462 });
      const last = normalize({ x: 1919, y: 461, width: 8, height: 8 }, s);
      assert.equal(last.x + last.width, 1920);
      assert.equal(last.y + last.height, 462);
      assert.ok(
        [last.x, last.y, last.width, last.height].every(Number.isInteger),
      );
      assert.deepEqual(normalize({ ...last }, s), last);
    }
});
test("fitted group movement preserves cell spans at bottom boundary", async () => {
  const { moveGroup, gridGuides } = await import("./src/grid.ts");
  const s = {
    ...scene,
    canvas: {
      ...scene.canvas,
      grid: { enabled: true, size: 80, gap: 0, fit: true },
    },
  };
  const items = [
    { id: "a", x: 0, y: 0, width: 80, height: 77 },
    { id: "b", x: 0, y: 77, width: 80, height: 77 },
  ];
  const moved = moveGroup(items, "a", 0, 900, s);
  assert.deepEqual(
    moved.map((r) => [r.y, r.height]),
    [
      [308, 77],
      [385, 77],
    ],
  );
  for (const r of moved) assert.deepEqual(normalize({ ...r }, s), r);
  const guide = gridGuides(s);
  assert.equal(guide.height, 462);
  assert.ok(guide.lines.includes("M0 385H1920"));
});
test("fitted cells keep gutter spacing when placed and resized", async () => {
  const { gridMetrics, snapBounds } = await import("./src/grid.ts");
  const s = {
    canvas: {
      ...scene.canvas,
      grid: { enabled: true, size: 40, gap: 8, fit: true },
    },
    components: [],
  };
  const m = gridMetrics(s);
  assert.deepEqual([m.columns, m.rows, m.width, m.height], [40, 10, 1920, 462]);
  const first = place({ x: 0, y: 0, width: 40, height: 40 }, s);
  s.components.push({ ...first, visible: true });
  const next = place({ x: 0, y: 0, width: 40, height: 40 }, s);
  assert.equal(next.x - (first.x + first.width), 8);
  const resized = snapBounds({ x: 1880, y: 423, width: 40, height: 39 }, s);
  assert.deepEqual(resized, { x: 1880, y: 423, width: 40, height: 39 });
});

test('rotation swaps logical canvas and component axes and roundtrips', async () => {
  const {rotateScene}=await import('./src/grid.ts');
  const s={canvas:{width:1920,height:462},components:[{x:80,y:77,width:320,height:154}]};
  rotateScene(s,90);
  assert.deepEqual([s.canvas.width,s.canvas.height],[462,1920]);
  assert.deepEqual(s.components[0],{x:77,y:80,width:154,height:320});
  rotateScene(s,270);
  assert.deepEqual(s.components[0],{x:77,y:80,width:154,height:320});
  rotateScene(s,0);
  assert.deepEqual(s.components[0],{x:80,y:77,width:320,height:154});
});


test('logical counts match Rust boundaries, preserve relative layout, and rotate grid axes',async()=>{
 const {logicalGrid,gridMetrics,cellRect,setCellField,rotateScene}=await import('./src/grid.ts');
 const old={canvas:{width:1920,height:462,grid:{enabled:true,size:20}},components:[{id:'one',x:80,y:77,width:320,height:154}]};
 const next=logicalGrid(old,24,6),m=gridMetrics(next);
 assert.deepEqual([m.columns,m.rows,m.offsetX,m.offsetY],[24,6,8,8]);
 assert.ok(Math.abs(m.cellWidth-71.6666667)<0.0001);
 assert.ok(Math.abs(m.cellHeight-67.6666667)<0.0001);
 assert.deepEqual(cellRect(next.components[0],next),{col:1,row:1,columns:4,rows:2});
 setCellField(next.components[0],'x',23,next);
 assert.equal(next.components[0].x,1601);
 assert.equal(next.components[0].x+next.components[0].width,1912);
 rotateScene(next,90); normalize(next.components[0],next);
 assert.deepEqual([next.canvas.grid.columns,next.canvas.grid.rows],[6,24]);
 assert.deepEqual(cellRect(next.components[0],next),{col:1,row:20,columns:2,rows:4});
 assert.equal(old.canvas.grid.mode,undefined);
 const dense=logicalGrid(old,48,12);assert.equal(gridMetrics(dense).rows,12);
});

test('logical grid previews accept Vue reactive scenes without changing the original', async () => {
 const {reactive}=await import('vue');
 const {logicalGrid,logicalDensities,gridMetrics}=await import('./src/grid.ts');
 const scene=reactive({canvas:{width:1920,height:462,grid:{mode:'pixel',enabled:true,size:20,gap:0,fit:true}},components:[{id:'weather',x:240,y:0,width:240,height:141,props:{city:'太原'},bindings:{weather:'weather.locations'}}]});
 const original=JSON.stringify(scene);
 for(const d of logicalDensities){
  const next=logicalGrid(scene,d.columns,d.rows),m=gridMetrics(next);
  assert.equal(next.canvas.grid.mode,'logical');
  assert.deepEqual([m.columns,m.rows],[d.columns,d.rows]);
  assert.deepEqual(next.components[0].bindings,{weather:'weather.locations'});
  next.components[0].props.city='上海';
  assert.equal(JSON.stringify(scene),original,'preview/cancel must not mutate the active scene');
 }
});

test('logical cells have equal gutters and outer margins through moving, resizing and rotation', async () => {
 const {logicalGrid,logicalDensities,gridMetrics,cellRect,setCellField,moveGroup,snapBounds,rotateScene,gridGuides}=await import('./src/grid.ts');
 for(const d of logicalDensities){
  const s=logicalGrid({canvas:{width:1920,height:462,grid:{size:20}},components:[]},d.columns,d.rows);
  const first=normalize({id:'first',x:0,y:0,width:40,height:38},s);
  const next={...first,id:'next'};
  setCellField(next,'x',1,s);
  assert.deepEqual([first.x,first.y],[8,8]);
  assert.equal(next.x-first.x-first.width,8);
  const below={...first};setCellField(below,'y',1,s);
  assert.equal(below.y-first.y-first.height,8);
  const moved=moveGroup([first,next],'first',9999,9999,s);
  assert.equal(moved[1].x+moved[1].width,1912);
  assert.equal(moved[0].y+moved[0].height,454);
  assert.equal(moved[1].x-moved[0].x-moved[0].width,8);
  for(const c of moved){
   const aligned=normalize({...c},s);
   assert.deepEqual([aligned.x,aligned.y,aligned.width,aligned.height],[c.x,c.y,c.width,c.height]);
  }
  const full=snapBounds({...first,x:8,y:8,width:1904,height:446},s);
  assert.deepEqual([full.x,full.y,full.width,full.height],[8,8,1904,446]);
  s.components=[first,next];rotateScene(s,90);
  for(const c of s.components)normalize(c,s);
  assert.deepEqual(cellRect(s.components[1],s),{col:0,row:1,columns:1,rows:1});
  assert.equal(s.components[1].y-s.components[0].y-s.components[0].height,8);
  const m=gridMetrics(s),guides=gridGuides(s);
  assert.deepEqual([m.offsetX,m.offsetY,guides.width,guides.height],[8,8,462,1920]);
  assert.ok(guides.lines.startsWith('M8 8'));
 }
});

test('logical spacing preserves automatic information tiers', async () => {
 const {logicalGrid,cellRect}=await import('./src/grid.ts');
 const s=logicalGrid({canvas:{width:1920,height:462,grid:{size:20}},components:[{x:0,y:0,width:240,height:385}]},48,12);
 const c=s.components[0];
 assert.equal(cellRect(c,s).columns,6);
 assert.ok(c.width<240);
 assert.equal(inferVariant(c.width,c.height,s),'normal');
 const cpu=logicalGrid({canvas:{width:1920,height:462,grid:{size:20}},components:[{x:0,y:0,width:400,height:385}]},48,12).components[0];
 assert.equal(inferVariant(cpu.width,cpu.height,s),'large');
});

const petMeta={sizes:{mini:presets.mini,normal:presets.normal,large:presets.large},minimum_size:presets.mini};
test("pet presets start at mini and keep physical minima after logical cell rounding",()=>{
 assert.deepEqual(componentVariants(petMeta),['mini','normal','large']);assert.deepEqual(componentVariants({}),['nano','mini','normal','large']);
 for(const logical of [false,true])for(const gap of [0,8]){
  const s={canvas:{width:1920,height:462,grid:{mode:logical?'logical':'pixel',enabled:logical,columns:24,rows:6,size:20,gap}},components:[]};
  const r=componentPreset(petMeta,'nano',{id:'p',component:'pet.dsh',x:0,y:0},s);assert.equal(r.variant,'mini');assert.ok(r.width>=160&&r.height>=80);
  if(logical)assert.ok(r.cell.rows>=2);else assert.deepEqual([r.width,r.height],[160,80]);
 }
});
test("pet edit minimum rejects new and changed nano while preserving untouched old instances",()=>{
 const legacy={id:'p',component:'pet.dsh',variant:'nano',x:0,y:0,width:80,height:40,props:{fps:6}};const before={components:[legacy]};const metadata={'pet.dsh':petMeta};
 assert.equal(componentEditError(before,structuredClone(before),metadata),'');
 assert.equal(componentEditError(before,{components:[{...legacy},{id:'text',component:'text.label',width:80,height:40}]},metadata),'');
 for(const bad of [{...legacy,props:{fps:5}},{...legacy,id:'copy'},{...legacy,width:159,height:80,variant:'mini'},{...legacy,width:160,height:79,variant:'mini'}])assert.match(componentEditError(before,{components:[bad]},metadata),/160×80/);
 assert.match(componentEditError({components:[]},before,metadata),/160×80/);
 assert.equal(componentEditError(before,{components:[{...legacy,width:160,height:80,variant:'mini'}]},metadata),'');
});

test('footprint variants take precedence and free widgets retain quick presets', async()=>{
 const {footprintPx,logicalGrid}=await import('./src/grid.ts');
 const s=logicalGrid({canvas:{width:1920,height:462,grid:{size:20}},components:[]},48,12);
 const meta={sizes:presets,footprints:{mini:{columns:5,rows:8},normal:{columns:6,rows:10}}};
 assert.deepEqual(componentVariants(meta),['mini','normal']);
 assert.deepEqual(footprintPx(meta,'mini',s),{width:191,height:295});
 assert.equal(footprintPx({},'mini',s),null);
 assert.equal(footprintPx(meta,'mini',{...s,canvas:{...s.canvas,grid:{...s.canvas.grid,enabled:false}}}),null);
 assert.equal(footprintPx(meta,'mini',scene),null);
 assert.deepEqual(componentPreset({},'normal',{x:8,y:8},s),normalize({x:8,y:8,...presets.normal,variant:'normal'},s));
});

test('all 63 Rust footprints ceil into three densities and preset positions stay on cell edges', async()=>{
 const {readFileSync}=await import('node:fs');
 const {footprintPx,logicalGrid,logicalDensities,gridMetrics,cellRect}=await import('./src/grid.ts');
 assert.deepEqual(logicalDensities.map(d=>[d.columns,d.rows]),[[48,12],[40,10],[32,8]]);
 // Read the Rust source of truth rather than maintaining a second footprint matrix.
 const source=readFileSync(new URL('../src/studio/footprints.rs',import.meta.url),'utf8');
 const entries=[...source.matchAll(/\("([\w.]+)", \[(.*?)\]\)/g)];
 assert.equal(entries.length,17);
 let count=0;
 for(const [,id,pairs] of entries){
  const footprints=Object.fromEntries([...pairs.matchAll(/\((\d+), (\d+)\)/g)].flatMap(([,c,r],i)=>+c?[[['nano','mini','normal','large'][i],{columns:+c,rows:+r}]]:[]));
  const meta={footprints};
  const anchorScene=logicalGrid({canvas:{width:1920,height:462,grid:{size:20}},components:[]},48,12);
  for(const v of componentVariants(meta)){
   count++;
   const anchor=footprintPx(meta,v,anchorScene);
   for(const d of logicalDensities){
    const s=logicalGrid(anchorScene,d.columns,d.rows),m=gridMetrics(s);
    const f=footprintPx(meta,v,s);
    const cols=d.columns===48?footprints[v].columns:Math.ceil((anchor.width+m.gap)/m.stepX);
    const rows=d.rows===12?footprints[v].rows:Math.ceil((anchor.height+m.gap)/m.stepY);
    assert.ok(cols<=m.columns&&rows<=m.rows,`${id}/${v}/${d.label} must fit`);
    assert.ok(f.width>=anchor.width&&f.height>=anchor.height,`${id}/${v}/${d.label} must not shrink`);
    if(footprints[v].rows===12)assert.equal(rows,m.rows);
    for(const x of [8,251,1900]){
     const r=componentPreset(meta,v,{x,y:99},s),cell=cellRect(r,s);
     assert.deepEqual([cell.columns,cell.rows],[cols,rows]);
     assert.equal(r.x,8+Math.round(cell.col*m.stepX));
     assert.equal(r.width,Math.round((cell.col+cols)*m.stepX)-Math.round(cell.col*m.stepX)-8);
     assert.equal(r.height,Math.round((cell.row+rows)*m.stepY)-Math.round(cell.row*m.stepY)-8);
    }
   }
  }
 }
 assert.equal(count,63);
});
