<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { store } from "@/store";
import LevelColumn from "./LevelColumn.vue";

const scroller = ref<HTMLElement | null>(null);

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
  <div ref="scroller" class="columns">
    <LevelColumn
      v-for="(column, index) in store.columns"
      :key="`${index}:${column.path}`"
      :column="column"
      :index="index"
      :active="index === store.active"
    />
  </div>
</template>
