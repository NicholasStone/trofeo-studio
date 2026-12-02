<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from "vue";
import { EditorView, basicSetup } from "codemirror";
import { HighlightStyle, syntaxHighlighting, StreamLanguage } from "@codemirror/language";
import { tags } from "@lezer/highlight";
import { lua } from "@codemirror/legacy-modes/mode/lua";
import { toml } from "@codemirror/legacy-modes/mode/toml";

const props = defineProps<{ modelValue: string; language: string }>();
const emit = defineEmits<{ (e: "update:modelValue", v: string): void }>();
const el = ref<HTMLElement>();
let view: EditorView | undefined;
let internal = false;
function create() {
  view?.destroy();
  view = new EditorView({
    parent: el.value,
    doc: props.modelValue,
    extensions: [
      basicSetup,
      syntaxHighlighting(HighlightStyle.define([
        {tag:tags.keyword,color:"var(--accent)"},{tag:tags.string,color:"var(--green)"},
        {tag:tags.number,color:"var(--yellow)"},{tag:tags.comment,color:"var(--muted)"},
        {tag:tags.invalid,color:"var(--red)"},{tag:tags.variableName,color:"var(--text)"},
      ])),
      EditorView.theme({
        "&":{backgroundColor:"var(--background)",color:"var(--text)"},
        ".cm-content":{caretColor:"var(--accent)"},
        ".cm-gutters":{backgroundColor:"var(--surface)",color:"var(--muted)",borderColor:"var(--border)"},
        ".cm-activeLine, .cm-activeLineGutter":{backgroundColor:"var(--selected)"},
        "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection":{backgroundColor:"var(--selected) !important"},
        ".cm-cursor":{borderLeftColor:"var(--accent)"},
      }),
      StreamLanguage.define(props.language === "lua" ? lua : toml),
      EditorView.lineWrapping,
      EditorView.updateListener.of((u) => {
        if (u.docChanged && !internal)
          emit("update:modelValue", u.state.doc.toString());
      }),
    ],
  });
}
onMounted(create);
watch(() => props.language, create);
watch(
  () => props.modelValue,
  (v) => {
    if (view && view.state.doc.toString() !== v) {
      internal = true;
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: v },
      });
      internal = false;
    }
  },
);
onBeforeUnmount(() => view?.destroy());
</script>
<template><div ref="el" class="code-editor"></div></template>
