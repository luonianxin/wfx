<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import Icon from "./Icon.vue";
import {
  activeColumn,
  breadcrumbs,
  flash,
  gotoCrumb,
  openPath,
  store,
  toggleHidden,
  refresh,
} from "@/store";
import { resolvePath } from "@/lib/ipc";

const editing = ref(false);
const draft = ref("");
const inputRef = ref<HTMLInputElement | null>(null);
const menuOpen = ref(false);

const crumbs = computed(() => breadcrumbs());

const currentDrive = computed(() => {
  const path = activeColumn()?.path ?? "";
  const match = path.match(/^([A-Za-z]:)/);
  return match ? match[1] : "";
});

function beginEdit() {
  const column = activeColumn();
  if (!column) return;
  draft.value = column.path;
  editing.value = true;
  void nextTick(() => {
    inputRef.value?.focus();
    inputRef.value?.select();
  });
}

async function commit() {
  const value = draft.value.trim();
  if (!value) {
    editing.value = false;
    return;
  }
  try {
    const path = await resolvePath(value, activeColumn()?.path);
    editing.value = false;
    await openPath(path);
  } catch (error) {
    flash(String(error));
    inputRef.value?.focus();
  }
}

function onEnter(event: KeyboardEvent) {
  if (event.isComposing) return;
  void commit();
}

watch(
  () => store.pathEditRequest,
  () => beginEdit(),
);
</script>

<template>
  <div class="pathbar">
    <div class="drive-wrap">
      <button class="drive-button" title="切换驱动器" @click="menuOpen = !menuOpen">
        <Icon name="drive" :size="14" />
        <span>{{ currentDrive || "驱动器" }}</span>
        <Icon name="chevron-down" :size="12" />
      </button>
      <div v-if="menuOpen" class="menu-backdrop" @click="menuOpen = false" />
      <div v-if="menuOpen" class="drive-menu">
        <button
          v-for="drive in store.drives"
          :key="drive.path"
          class="drive-item"
          @click="menuOpen = false; openPath(drive.path)"
        >
          <Icon name="drive" :size="13" />
          <span>{{ drive.name }}</span>
          <span class="drive-kind">{{ drive.kind }}</span>
        </button>
        <div v-if="!store.drives.length" class="drive-empty">未检测到驱动器</div>
      </div>
    </div>

    <input
      v-if="editing"
      ref="inputRef"
      v-model="draft"
      class="path-input"
      spellcheck="false"
      @keydown.enter.prevent="onEnter($event)"
      @keydown.esc.prevent="editing = false"
      @blur="editing = false"
    />

    <div v-else class="crumbs" @dblclick="beginEdit()">
      <template v-for="(crumb, index) in crumbs" :key="crumb.path">
        <Icon v-if="index > 0" name="chevron-right" :size="11" class="crumb-sep" />
        <button
          class="crumb"
          :class="{ current: index === crumbs.length - 1 }"
          :title="crumb.path"
          @click="gotoCrumb(crumb.path)"
        >
          {{ crumb.label }}
        </button>
      </template>
    </div>

    <button class="icon-btn" title="编辑路径 (Ctrl+L)" @click="beginEdit()">
      <Icon name="pencil" :size="14" />
    </button>
    <button
      class="icon-btn"
      :title="store.settings?.showHidden ? '隐藏隐藏文件 (Ctrl+H)' : '显示隐藏文件 (Ctrl+H)'"
      @click="toggleHidden()"
    >
      <Icon :name="store.settings?.showHidden ? 'eye' : 'eye-off'" :size="14" />
    </button>
    <button class="icon-btn" title="刷新 (F5)" @click="refresh()">
      <Icon name="refresh" :size="14" />
    </button>
  </div>
</template>
