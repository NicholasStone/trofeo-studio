export const variants = ["nano", "mini", "normal", "large"] as const;
export type Variant = (typeof variants)[number];
// [0.18.6] 像素模式退役，保留读取兼容，近期删除
// export const densities = [
//   { label: "密集", size: 20 },
//   { label: "中等", size: 40 },
//   { label: "大网格", size: 80 },
// ];
export const presets: Record<Variant, { width: number; height: number }> = {
  nano: { width: 80, height: 40 },
  mini: { width: 160, height: 80 },
  normal: { width: 320, height: 160 },
  large: { width: 480, height: 320 },
};
export function inferVariant(w: number, h: number, scene?: any): Variant {
  if (scene?.canvas.grid?.mode === "logical") {
    const m = gridMetrics(scene);
    w = span(w, m.x) * scene.canvas.width / m.columns;
    h = span(h, m.y) * scene.canvas.height / m.rows;
  }
  return w < 120 || h < 60
    ? "nano"
    : w < 240 || h < 120
      ? "mini"
      : w < 400 || h < 240
        ? "normal"
        : "large";
}
type Axis = { count: number; gap: number; offset: number; pitch: number; extent: number };
function axis(limit: number, size: number, gap: number, fit: boolean, logicalCount?: number): Axis {
  const nominal = size + gap;
  const count = logicalCount ?? (fit
    ? Math.max(
        1,
        Math.min(
          Math.floor((limit + gap) / (8 + gap)),
          Math.round((limit + gap) / nominal),
        ),
      )
    : Math.floor((limit + gap) / nominal));
  const offset = logicalCount ? gap : 0;
  const pitch = logicalCount ? (limit - gap) / count : fit ? (limit + gap) / count : nominal;
  return { count, gap, offset, pitch, extent: offset + Math.round(count * pitch) - gap };
}
function edge(a: Axis, index: number): number {
  return a.offset + Math.round(index * a.pitch);
}
function span(length: number, a: Axis): number {
  return Math.max(1, Math.min(a.count, Math.round((length + a.gap) / a.pitch)));
}
function normalizeAxis(
  position: number,
  length: number,
  a: Axis,
): [number, number] {
  const cells = span(length, a),
    start = Math.max(
      0,
      Math.min(a.count - cells, Math.round((position - a.offset) / a.pitch)),
    );
  const x = edge(a, start);
  return [x, edge(a, start + cells) - a.gap - x];
}
export function gridMetrics(scene: any) {
  const enabled = !!scene?.canvas.grid?.enabled;
  const size = enabled ? scene.canvas.grid.size : 1,
    gap = enabled ? scene.canvas.grid.gap || 0 : 0;
  const fit = enabled && !!scene.canvas.grid.fit;
  const logical=scene?.canvas.grid?.mode === "logical";
  const x = axis(scene?.canvas.width || 1920, size, gap, fit,logical ? scene.canvas.grid.columns : undefined),
    y = axis(scene?.canvas.height || 462, size, gap, fit,logical ? scene.canvas.grid.rows : undefined);
  return {
    size,
    gap,
    fit,
    x,
    y,
    step: x.pitch,
    stepX: x.pitch,
    stepY: y.pitch,
    offsetX: x.offset,
    offsetY: y.offset,
    columns: x.count,
    rows: y.count,
    width: x.extent,
    height: y.extent,
    cellWidth: x.pitch - gap,
    cellHeight: y.pitch - gap,
  };
}
export function gridStep(scene: any, direction: "x" | "y" = "x"): number {
  const m = gridMetrics(scene);
  return direction === "x" ? m.stepX : m.stepY;
}
export function gridSpan(
  length: number,
  scene: any,
  direction: "x" | "y" = "x",
): number {
  const m = gridMetrics(scene);
  return span(length, m[direction]);
}
export function snap(value: number, step: number): number {
  return Math.round(value / step) * step;
}
export function normalize(rect: any, scene: any): any {
  if (!scene.canvas.grid?.enabled) return rect;
  const m = gridMetrics(scene);
  [rect.x, rect.width] = normalizeAxis(rect.x, rect.width, m.x);
  [rect.y, rect.height] = normalizeAxis(rect.y, rect.height, m.y);
  if(scene.canvas.grid.mode==="logical") rect.cell=cellRect(rect,scene);
  else delete rect.cell;
  return rect;
}
export function snapBounds(box: any, scene: any): any {
  if (!scene.canvas.grid?.enabled)
    return box.width >= 8 && box.height >= 8
      ? {
          ...box,
          x: Math.round(box.x),
          y: Math.round(box.y),
          width: Math.round(box.width),
          height: Math.round(box.height),
        }
      : null;
  const m = gridMetrics(scene);
  const xi = Math.round((box.x - m.offsetX) / m.x.pitch),
    yi = Math.round((box.y - m.offsetY) / m.y.pitch);
  const xe = Math.round((box.x - m.offsetX + box.width + m.gap) / m.x.pitch),
    ye = Math.round((box.y - m.offsetY + box.height + m.gap) / m.y.pitch);
  if (xi < 0 || yi < 0 || xe > m.columns || ye > m.rows || xe <= xi || ye <= yi)
    return null;
  const x = edge(m.x, xi),
    y = edge(m.y, yi);
  return {
    ...box,
    x,
    y,
    width: edge(m.x, xe) - m.gap - x,
    height: edge(m.y, ye) - m.gap - y,
  };
}
export function moveGroup(
  items: any[],
  activeId: string,
  targetX: number,
  targetY: number,
  scene: any,
): any[] {
  const active = items.find((c) => c.id === activeId);
  if (!active) return [];
  if (!scene.canvas.grid?.enabled)
    return items.map((c) => ({
      ...c,
      x: Math.round(c.x + targetX - active.x),
      y: Math.round(c.y + targetY - active.y),
    }));
  const m = gridMetrics(scene);
  const specs = items.map((c) => ({
    c,
    col: Math.round((c.x - m.offsetX) / m.x.pitch),
    row: Math.round((c.y - m.offsetY) / m.y.pitch),
    cols: span(c.width, m.x),
    rows: span(c.height, m.y),
  }));
  let dx = Math.round((targetX - m.offsetX) / m.x.pitch) - Math.round((active.x - m.offsetX) / m.x.pitch),
    dy = Math.round((targetY - m.offsetY) / m.y.pitch) - Math.round((active.y - m.offsetY) / m.y.pitch);
  dx = Math.max(
    -Math.min(...specs.map((v) => v.col)),
    Math.min(dx, Math.min(...specs.map((v) => m.columns - v.col - v.cols))),
  );
  dy = Math.max(
    -Math.min(...specs.map((v) => v.row)),
    Math.min(dy, Math.min(...specs.map((v) => m.rows - v.row - v.rows))),
  );
  return specs.map(({ c, col, row, cols, rows }) => {
    const x = edge(m.x, col + dx),
      y = edge(m.y, row + dy);
    return {
      ...c,
      x,
      y,
      width: edge(m.x, col + dx + cols) - m.gap - x,
      height: edge(m.y, row + dy + rows) - m.gap - y,
    };
  });
}
export function place(rect: any, scene: any): any {
  normalize(rect, scene);
  const m = gridMetrics(scene),
    cols = span(rect.width, m.x),
    rows = span(rect.height, m.y);
  const obstacles = scene.components.filter((c: any) => c.visible);
  for (let row = 0; row <= m.rows - rows; row++)
    for (let col = 0; col <= m.columns - cols; col++) {
      const x = edge(m.x, col),
        y = edge(m.y, row),
        width = edge(m.x, col + cols) - m.gap - x,
        height = edge(m.y, row + rows) - m.gap - y;
      if (
        !obstacles.some(
          (c: any) =>
            x < c.x + c.width + m.gap &&
            x + width + m.gap > c.x &&
            y < c.y + c.height + m.gap &&
            y + height + m.gap > c.y,
        )
      )
        return { ...rect, x, y, width, height };
    }
  return rect;
}
export function gridGuides(scene: any) {
  const m = gridMetrics(scene);
  let lines = `M${m.offsetX} ${m.offsetY}H${m.width}V${m.height}H${m.offsetX}Z`,
    gutters = "";
  if (m.offsetX || m.offsetY) {
    const {width, height} = scene.canvas;
    gutters = `M0 0H${width}V${m.offsetY}H0ZM0 ${m.height}H${width}V${height}H0ZM0 ${m.offsetY}H${m.offsetX}V${m.height}H0ZM${m.width} ${m.offsetY}H${width}V${m.height}H${m.width}Z`;
  }
  for (let i = 1; i < m.columns; i++) {
    const x = edge(m.x, i);
    lines += `M${x} ${m.offsetY}V${m.height}`;
    if (m.gap > 0) gutters += `M${x - m.gap} ${m.offsetY}h${m.gap}v${m.height-m.offsetY}h${-m.gap}Z`;
  }
  for (let i = 1; i < m.rows; i++) {
    const y = edge(m.y, i);
    lines += `M${m.offsetX} ${y}H${m.width}`;
    if (m.gap > 0)
      gutters += `M${m.offsetX} ${y - m.gap}h${m.width-m.offsetX}v${m.gap}h${m.offsetX-m.width}Z`;
  }
  return { width: scene.canvas.width, height: scene.canvas.height, lines, gutters };
}

export function rotateScene(scene: any, degrees: number) {
  const old = scene.canvas.rotation || 0;
  if ((old % 180) !== (degrees % 180)) {
    const { width, height } = scene.canvas;
    [scene.canvas.width, scene.canvas.height] = [height, width];
    if(scene.canvas.grid?.mode==="logical") [scene.canvas.grid.columns,scene.canvas.grid.rows]=[scene.canvas.grid.rows,scene.canvas.grid.columns];
    for (const c of scene.components) {
      [c.x, c.y] = [c.y, c.x];
      [c.width, c.height] = [c.height, c.width];
    }
  }
  scene.canvas.rotation = degrees;
}

export const logicalDensities=[{label:"小格",columns:48,rows:12},{label:"中格",columns:40,rows:10},{label:"大格",columns:32,rows:8}];
export function cellRect(rect:any,scene:any){
 const m=gridMetrics(scene);
 return {col:Math.round((rect.x-m.offsetX)/m.stepX),row:Math.round((rect.y-m.offsetY)/m.stepY),columns:span(rect.width,m.x),rows:span(rect.height,m.y)};
}
export function setCellField(rect:any,key:string,value:number,scene:any){
 const m=gridMetrics(scene),r=cellRect(rect,scene);
 const k=({x:"col",y:"row",width:"columns",height:"rows"} as Record<string,string>)[key];
 const next={...r,[k]:Math.round(value)};
 rect.x=edge(m.x,next.col);rect.y=edge(m.y,next.row);
 rect.width=edge(m.x,next.col+next.columns)-m.gap-rect.x;
 rect.height=edge(m.y,next.row+next.rows)-m.gap-rect.y;
 return normalize(rect,scene);
}
export function logicalGrid(scene:any,columns:number,rows:number){
 const next=JSON.parse(JSON.stringify(scene));
 if((next.canvas.rotation||0)%180!==0) [columns,rows]=[rows,columns];
 next.canvas.grid={...next.canvas.grid,mode:"logical",enabled:true,columns,rows,gap:8};
 for(const c of next.components) normalize(c,next);
 return next;
}

// Footprints only constrain explicit creation/size selection in an enabled logical
// grid. Loading old geometry and rendering responsive Lua never invokes this path.
export function footprintPx(meta: any, variant: Variant, scene: any): {width: number; height: number} | null {
  const footprint=meta?.footprints?.[variant];
  if(!footprint || !scene?.canvas.grid?.enabled || scene.canvas.grid.mode!=="logical")return null;
  const m=gridMetrics(scene),rotated=(scene.canvas.rotation||0)%180!==0;
  const columns=rotated?footprint.rows:footprint.columns, rows=rotated?footprint.columns:footprint.rows;
  const anchorX=axis(scene.canvas.width,m.size,m.gap,m.fit,rotated?12:48);
  const anchorY=axis(scene.canvas.height,m.size,m.gap,m.fit,rotated?48:12);
  // Round the anchor's real pixel edges first, then ceil into the target grid.
  // Coarser densities may enlarge a widget but must never lower its content budget.
  const cols=m.columns===anchorX.count?columns:Math.ceil((edge(anchorX,columns)-edge(anchorX,0))/m.stepX);
  const rs=m.rows===anchorY.count?rows:Math.ceil((edge(anchorY,rows)-edge(anchorY,0))/m.stepY);
  return {width:edge(m.x,cols)-edge(m.x,0)-m.gap,height:edge(m.y,rs)-edge(m.y,0)-m.gap};
}
export function componentVariants(meta: any): Variant[] {
  return variants.filter(v => (meta?.footprints ?? meta?.sizes ?? presets)[v]);
}
export function componentPreset(meta: any, desired: Variant, rect: any, scene: any): any {
  const available=componentVariants(meta),v=available.includes(desired)?desired:available[0];
  const next={...rect,...(footprintPx(meta,v,scene) ?? meta?.sizes?.[v] ?? presets[v]),variant:v};
  normalize(next,scene);
  if(meta?.minimum_size && scene.canvas.grid.enabled) {
    const m=gridMetrics(scene);
    // A logical one-row mini can round to 77px, below the 80px physical minimum.
    // Explicit preset selection grows by whole cells; existing instances never do.
    for(const [key,step,count] of [['width',m.stepX,m.columns],['height',m.stepY,m.rows]] as const) {
      for(let n=0;next[key]<meta.minimum_size[key] && n<count;n++) {
        const old=next[key];next[key]+=step;normalize(next,scene);if(next[key]<=old)break;
      }
    }
  }
  return next;
}
export function componentEditError(before: any, after: any, metadata: Record<string,any>): string {
  for(const c of after.components) {
    const minimum=metadata[c.component]?.minimum_size;
    if(!minimum || (c.width>=minimum.width && c.height>=minimum.height && c.variant!=='nano'))continue;
    const previous=before.components.find((p:any)=>p.id===c.id);
    // Both objects originate from the same cloned editor scene. Unchanged old
    // instances may accompany another widget's edit; editing one requires mini.
    if(previous && JSON.stringify(previous)===JSON.stringify(c))continue;
    return '宠物最小为 mini（160×80）；旧 nano 仅保留渲染，编辑请先选择 mini 或更大档位';
  }
  return '';
}
