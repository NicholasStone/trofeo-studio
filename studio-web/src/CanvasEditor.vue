<script setup lang="ts">
import Konva from "konva";
import { footprintPx, gridGuides, gridMetrics, moveGroup, normalize, snapBounds } from "./grid";
import {
  computed,
  onMounted,
  onBeforeUnmount,
  ref,
  watch,
  nextTick,
} from "vue";
const p = defineProps<{
  scene: any;
  metadata: Record<string, any>;
  selected: string | null;
  selection: string[];
  image: string;
  scale: number;
  grid: boolean;
  live: boolean;
  themeKey: string;
}>();
const emit = defineEmits<{
  (e: "select", v: string | null, additive?: boolean): void;
  (e: "transform", id: string, v: any): void;
  (e: "transform-many", values: any[]): void;
}>();
const host = ref<HTMLDivElement>();
let stage: Konva.Stage | undefined;
let layer: Konva.Layer;
let transformer: Konva.Transformer;
const metrics = computed(()=>gridMetrics(p.scene));
const guides = computed(() => (p.scene ? gridGuides(p.scene) : null));
function draw() {
  if (!stage || !p.scene) return;
  stage.width(p.scene.canvas.width);
  stage.height(p.scene.canvas.height);
  layer.destroyChildren();
  const ids = p.selection.length ? p.selection : p.selected ? [p.selected] : [];
  for (const c of p.scene.components) {
    if (!c.visible) continue;
    const rect = new Konva.Rect({
      id: c.id,
      x: c.x,
      y: c.y,
      width: c.width,
      height: c.height,
      draggable: !c.locked && !p.live,
      fill: "rgba(0,0,0,0.001)",
      stroke: ids.includes(c.id) && !p.live ? getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() : undefined,
      strokeWidth: 2,
    });
    rect.on("click tap", (e) =>
      emit("select", c.id, !!(e.evt as MouseEvent).shiftKey),
    );
    let partners: {
      node: Konva.Node;
      x: number;
      y: number;
      width: number;
      height: number;
    }[] = [];
    let origin = { x: 0, y: 0, width: 0, height: 0 };
    rect.on("dragstart", () => {
      origin = {
        x: rect.x(),
        y: rect.y(),
        width: rect.width(),
        height: rect.height(),
      };
      partners = ids.includes(c.id)
        ? layer
            .getChildren()
            .filter(
              (n) =>
                n !== rect &&
                ids.includes(n.id()) &&
                !p.scene.components.find((i: any) => i.id === n.id())?.locked,
            )
            .map((n) => ({
              node: n,
              x: n.x(),
              y: n.y(),
              width: n.width(),
              height: n.height(),
            }))
        : [];
    });
    rect.on("dragmove", () => {
      const group = [{ node: rect, ...origin }, ...partners];
      const moved = moveGroup(
        group.map((q) => ({
          id: q.node.id(),
          x: q.x,
          y: q.y,
          width: q.width,
          height: q.height,
        })),
        rect.id(),
        rect.x(),
        rect.y(),
        p.scene,
      );
      for (const value of moved) {
        const n = group.find((q) => q.node.id() === value.id)!.node;
        n.position({ x: value.x, y: value.y });
        n.size({ width: value.width, height: value.height });
      }
    });
    rect.on("dragend", () => {
      emit(
        "transform-many",
        [rect, ...partners.map((q) => q.node)].map((n) => ({
          id: n.id(),
          x: Math.round(n.x()),
          y: Math.round(n.y()),
        })),
      );
    });
    layer.add(rect);
  }
  transformer = new Konva.Transformer({
    rotateEnabled: false,
    ignoreStroke: true,
    flipEnabled: false,
    keepRatio: false,
    anchorSize: 9,
    borderStroke: getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(),
    anchorStroke: getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(),
    anchorFill: getComputedStyle(document.documentElement).getPropertyValue("--surface").trim(),
    boundBoxFunc: (old, b) => snapBounds(b, p.scene) || old,
  });
  layer.add(transformer);
  // A mixed selection still moves as a group, but only all-free selections resize.
  const fixed=ids.some(id=>{
    const c=p.scene.components.find((c:any)=>c.id===id);
    return c && footprintPx(p.metadata[c.component],c.variant,p.scene)!==null;
  });
  if (!p.live && !fixed) {
    transformer.nodes(
      ids
        .map((id) => layer.findOne((n: Konva.Node) => n.id() === id))
        .filter(
          (n): n is Konva.Node =>
            !!n &&
            !p.scene.components.find((c: any) => c.id === n.id())?.locked,
        ),
    );
  }
  transformer.on("transformend", () => {
    const values = transformer.nodes().map((n) => {
      const r = n as Konva.Rect;
      const v = {
        id: r.id(),
        x: Math.round(r.x()),
        y: Math.round(r.y()),
        width: Math.max(8, Math.round(r.width() * r.scaleX())),
        height: Math.max(8, Math.round(r.height() * r.scaleY())),
      };
      r.scale({ x: 1, y: 1 });
      return normalize(v, p.scene);
    });
    emit("transform-many", values);
  });
  layer.draw();
}
onMounted(() => {
  stage = new Konva.Stage({ container: host.value!, width: 1920, height: 462 });
  layer = new Konva.Layer();
  stage.add(layer);
  stage.on("click tap", (e) => {
    if (e.target === stage) emit("select", null);
  });
  draw();
});
watch(
  () => [p.scene, p.metadata, p.selected, p.selection, p.live, p.themeKey],
  () => nextTick(draw),
  { deep: true },
);
onBeforeUnmount(() => stage?.destroy());
</script>
<template>
  <div
    class="canvas-frame"
    :style="{
      width: (scene?.canvas.width || 1920) * scale + 'px',
      height: (scene?.canvas.height || 462) * scale + 'px',
    }"
  >
    <div
      class="canvas-native"
      :style="{
        width: (scene?.canvas.width || 1920) + 'px',
        height: (scene?.canvas.height || 462) + 'px',
        transform: `scale(${scale})`,
        background: scene?.canvas.background,
      }"
    >
      <img
        v-if="image"
        :src="image"
        draggable="false"
        class="render-image"
        alt="Rust 渲染预览"
      />
      <svg
        v-if="grid && !live && guides"
        class="grid-overlay"
        :width="guides.width"
        :height="guides.height"
      >
        <g v-if="scene.canvas.grid.mode==='logical'" fill="var(--muted)" opacity="0.4" font-size="10"><text v-for="i in metrics.columns" :x="metrics.offsetX+Math.round((i-1)*metrics.stepX)+3" :y="metrics.offsetY+12">{{i-1}}</text><text v-for="i in metrics.rows" :x="metrics.offsetX+3" :y="metrics.offsetY+Math.round((i-1)*metrics.stepY)+25">{{i-1}}</text></g>
        <path
          :d="guides.lines"
          fill="none"
          stroke="var(--grid)"
          stroke-width="1"
        />
      </svg>
      <div ref="host" class="canvas-overlay" :class="{ 'is-live': live }"></div>
    </div>
  </div>
</template>
