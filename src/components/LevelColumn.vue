<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import type { ColumnState } from "@/types";
import { activateEntry, filteredEntries, focusColumn, openContextMenu } from "@/store";
import EntryRow from "./EntryRow.vue";

const ROW = 28;
const OVERSCAN = 6;

const props = defineProps<{
  column: ColumnState;
  index: number;
  active: boolean;
}>();

const scroller = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewport = ref(360);
let observer: ResizeObserver | null = null;

const rows = computed(() => filteredEntries(props.column));
const start = computed(() => Math.max(0, Math.floor(scrollTop.value / ROW) - OVERSCAN));
const end = computed(() =>
  Math.min(rows.value.length, Math.ceil((scrollTop.value + viewport.value) / ROW) + OVERSCAN),
);
const visible = computed(() => rows.value.slice(start.value, end.value));
const totalHeight = computed(() => rows.value.length * ROW);
const prefix = computed(() => props.column.filter.trim());

function updateViewport() {
  viewport.value = scroller.value?.clientHeight ?? 360;
}

function onScroll(event: Event) {
  scrollTop.value = (event.target as HTMLElement).scrollTop;
}

function scrollSelectedIntoView() {
  const element = scroller.value;
  if (!element || !props.active || props.column.selected < 0) return;
  const top = props.column.selected * ROW;
  if (top < element.scrollTop) {
    element.scrollTop = top;
  } else if (top + ROW > element.scrollTop + element.clientHeight) {
    element.scrollTop = top + ROW - element.clientHeight;
  }
}

watch(() => props.column.selected, scrollSelectedIntoView);
watch(() => props.active, scrollSelectedIntoView);

function onRowMenu(offset: number, event: MouseEvent) {
  const absolute = start.value + offset;
  const entry = rows.value[absolute] ?? null;
  void focusColumn(props.index, absolute);
  openContextMenu(event.clientX, event.clientY, entry);
}

function onEmptyMenu(event: MouseEvent) {
  openContextMenu(event.clientX, event.clientY, null);
}
watch(rows, () => {
  scrollTop.value = 0;
  if (scroller.value) scroller.value.scrollTop = 0;
  scrollSelectedIntoView();
});

onMounted(() => {
  updateViewport();
  if (scroller.value) {
    observer = new ResizeObserver(updateViewport);
    observer.observe(scroller.value);
  }
  scrollSelectedIntoView();
});

onUnmounted(() => observer?.disconnect());
</script>

<template>
  <div class="column" :class="{ active }">
    <div v-if="column.loading" class="column-state">加载中…</div>
    <div v-else-if="column.error" class="column-state error">{{ column.error }}</div>
    <div v-else-if="!rows.length" class="column-state">
      {{ column.filter ? "没有匹配项" : "空文件夹" }}
    </div>
    <div v-else ref="scroller" class="column-scroll" @scroll.passive="onScroll" @contextmenu.prevent.stop="onEmptyMenu">
      <div class="virtual" :style="{ height: `${totalHeight}px` }">
        <div :style="{ transform: `translateY(${start * ROW}px)` }">
          <EntryRow
            v-for="(entry, offset) in visible"
            :key="entry.path"
            :entry="entry"
            :selected="start + offset === column.selected"
            :prefix="prefix"
            @select="focusColumn(index, start + offset)"
            @open="activateEntry(index, start + offset)"
            @menu="onRowMenu(offset, $event)"
          />
        </div>
      </div>
    </div>
    <div v-if="column.truncated" class="column-note">文件过多，仅显示前 20000 项</div>
  </div>
</template>
