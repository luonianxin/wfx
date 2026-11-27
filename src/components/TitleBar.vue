<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { store } from "@/store";
import { winHide } from "@/lib/ipc";
import Icon from "./Icon.vue";

const appWindow = getCurrentWindow();
const maximized = ref(false);
let unlisten: UnlistenFn | undefined;

async function refreshMaximized() {
  maximized.value = await appWindow.isMaximized().catch(() => false);
}

async function toggleMaximize() {
  await appWindow.toggleMaximize().catch(() => undefined);
  await refreshMaximized();
}

function onTitleDoubleClick(event: MouseEvent) {
  if ((event.target as HTMLElement | null)?.closest("button")) return;
  void toggleMaximize();
}

onMounted(async () => {
  await refreshMaximized();
  unlisten = await appWindow.onResized(() => {
    void refreshMaximized();
  });
});

onUnmounted(() => unlisten?.());
</script>

<template>
  <header class="titlebar" @dblclick="onTitleDoubleClick">
    <div class="brand" data-tauri-drag-region>
      <span class="brand-dot" />
      <span>WFX</span>
    </div>
    <div class="titlebar-spacer" data-tauri-drag-region />
    <span class="titlebar-hint" data-tauri-drag-region>Ctrl+Alt+Space</span>
    <button class="icon-btn" title="设置 (Ctrl+,)" @click="store.settingsOpen = true">
      <Icon name="settings" :size="14" />
    </button>
    <button class="icon-btn" :title="maximized ? '还原' : '最大化'" @click="toggleMaximize()">
      <Icon :name="maximized ? 'restore' : 'maximize'" :size="14" />
    </button>
    <button class="icon-btn" title="隐藏 (Esc)" @click="winHide()">
      <Icon name="x" :size="14" />
    </button>
  </header>
</template>
