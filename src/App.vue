<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import TitleBar from "@/components/TitleBar.vue";
import PathBar from "@/components/PathBar.vue";
import ColumnView from "@/components/ColumnView.vue";
import FooterBar from "@/components/FooterBar.vue";
import SettingsPanel from "@/components/SettingsPanel.vue";
import * as ipc from "@/lib/ipc";
import {
  activeColumn,
  appendFilter,
  ascend,
  copyCurrent,
  descend,
  flash,
  init,
  move,
  moveToEdge,
  refresh,
  revealCurrent,
  setFilter,
  store,
  toggleHidden,
  trimFilter,
} from "@/store";

const unlisteners: UnlistenFn[] = [];

function isTypingTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element) return false;
  return (
    element.tagName === "INPUT" ||
    element.tagName === "TEXTAREA" ||
    element.isContentEditable
  );
}

function onKeyDown(event: KeyboardEvent) {
  if (store.settingsOpen) {
    if (event.key === "Escape") {
      event.preventDefault();
      store.settingsOpen = false;
    }
    return;
  }

  if (isTypingTarget(event.target)) return;

  const ctrl = event.ctrlKey;

  if (ctrl && event.key === ",") {
    event.preventDefault();
    store.settingsOpen = true;
    return;
  }
  if (ctrl && event.key.toLowerCase() === "l") {
    event.preventDefault();
    store.pathEditRequest += 1;
    return;
  }
  if (ctrl && event.key.toLowerCase() === "h") {
    event.preventDefault();
    void toggleHidden();
    return;
  }
  if (ctrl && event.key.toLowerCase() === "c") {
    event.preventDefault();
    void copyCurrent().then(() => {
      if (event.shiftKey) void ipc.winHide();
    });
    return;
  }
  if (ctrl && event.key === "Enter") {
    event.preventDefault();
    void revealCurrent();
    return;
  }
  if (event.key === "F5") {
    event.preventDefault();
    void refresh();
    return;
  }

  switch (event.key) {
    case "Escape":
      event.preventDefault();
      if (!trimFilter()) void ipc.winHide();
      return;
    case "ArrowDown":
      event.preventDefault();
      move(1);
      return;
    case "ArrowUp":
      event.preventDefault();
      move(-1);
      return;
    case "ArrowRight":
      event.preventDefault();
      void descend();
      return;
    case "ArrowLeft":
      event.preventDefault();
      void ascend();
      return;
    case "Enter":
      event.preventDefault();
      void descend();
      return;
    case "Backspace":
      event.preventDefault();
      if (!trimFilter()) void ascend();
      return;
    case "Home":
      event.preventDefault();
      moveToEdge("start");
      return;
    case "End":
      event.preventDefault();
      moveToEdge("end");
      return;
    case "PageDown":
      event.preventDefault();
      move(10);
      return;
    case "PageUp":
      event.preventDefault();
      move(-10);
      return;
  }

  if (event.key.length === 1 && !ctrl && !event.altKey && !event.metaKey) {
    event.preventDefault();
    appendFilter(event.key);
  }
}

onMounted(async () => {
  unlisteners.push(
    await listen("wfx:shown", () => {
      if (store.settingsOpen) store.settingsOpen = false;
      const column = activeColumn();
      if (column?.filter) void setFilter("");
      window.focus();
    }),
    await listen("wfx:refresh", () => {
      void refresh();
    }),
    await listen<string>("wfx:hotkey-failed", (event) => {
      flash(`热键注册失败：${event.payload}`);
    }),
  );

  window.addEventListener("keydown", onKeyDown);

  try {
    await init();
  } catch (error) {
    flash(String(error));
  }
  const hotkeyError = await ipc.hotkeyStatus().catch(() => null);
  if (hotkeyError) flash(`热键注册失败：${hotkeyError}`);
  await ipc.winReady().catch(() => undefined);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeyDown);
  for (const unlisten of unlisteners) unlisten();
});
</script>

<template>
  <div class="app">
    <TitleBar />
    <PathBar />
    <ColumnView />
    <FooterBar />
    <SettingsPanel v-if="store.settingsOpen" />
  </div>
</template>
