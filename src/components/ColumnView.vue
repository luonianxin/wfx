<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { openContextMenu, store } from "@/store";
import LevelColumn from "./LevelColumn.vue";

const scroller = ref<HTMLElement | null>(null);

function onEmptyArea(event: MouseEvent) {
  openContextMenu(event.clientX, event.clientY, null);
}

watch(
  () => [store.columns.length, store.active] as const,
  async () => {
    await nextTick();
    const element = scroller.value;
    if (element) element.scrollLeft = element.scrollWidth;
  },
  { flush: "post" },
);
</script>

<template>
  <div ref="scroller" class="columns" @contextmenu.prevent="onEmptyArea">
    <LevelColumn
      v-for="(column, index) in store.columns"
      :key="`${index}:${column.path}`"
      :column="column"
      :index="index"
      :active="index === store.active"
    />
  </div>
</template>
