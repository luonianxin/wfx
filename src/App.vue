<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { OpenRequest } from "@/types";
import TitleBar from "@/components/TitleBar.vue";
import PathBar from "@/components/PathBar.vue";
import ColumnView from "@/components/ColumnView.vue";
import FooterBar from "@/components/FooterBar.vue";
import SettingsPanel from "@/components/SettingsPanel.vue";
import ContextMenu from "@/components/ContextMenu.vue";
import PromptDialog from "@/components/PromptDialog.vue";
import InfoPanel from "@/components/InfoPanel.vue";
import ConfirmDialog from "@/components/ConfirmDialog.vue";
import * as ipc from "@/lib/ipc";
import {
  activeColumn,
  appendFilter,
  ascend,
  beginCreate,
  beginRename,
  cancelDelete,
  closeContextMenu,
  closeInfo,
  copyCurrent,
  copySelection,
  descend,
  flash,
  init,
  move,
  moveToEdge,
  openFromShell,
  openTerminalHere,
  paste,
  refresh,
  refreshVisible,
  requestDelete,
  revealCurrent,
  setFilter,
  showProperties,
  store,
  toggleHidden,
  trimFilter,
} from "@/store";

const unlisteners: UnlistenFn[] = [];
let lastShownRefresh = 0;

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
  if (store.pendingDelete) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancelDelete();
    }
    return;
  }

  if (store.prompt) {
    if (event.key === "Escape") {
      event.preventDefault();
      store.prompt = null;
    }
    return;
  }

  if (store.menu) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeContextMenu();
    }
    return;
  }

  if (store.info) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeInfo();
    }
    return;
  }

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
  if (ctrl && event.shiftKey && event.key.toLowerCase() === "n") {
    event.preventDefault();
    beginCreate("folder");
    return;
  }
  if (ctrl && event.shiftKey && event.key.toLowerCase() === "t") {
    event.preventDefault();
    void openTerminalHere("cmd");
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
    if (event.shiftKey) {
      void copyCurrent();
    } else {
      void copySelection(false);
    }
    return;
  }
  if (ctrl && event.key.toLowerCase() === "x") {
    event.preventDefault();
    void copySelection(true);
    return;
  }
  if (ctrl && event.key.toLowerCase() === "v") {
    event.preventDefault();
    void paste();
    return;
  }
  if (event.key === "F2") {
    event.preventDefault();
    beginRename();
    return;
  }
  if (event.altKey && event.key === "Enter") {
    event.preventDefault();
    void showProperties();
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
    case "Delete":
      event.preventDefault();
      requestDelete();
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
      const now = Date.now();
      if (now - lastShownRefresh > 1500) {
        lastShownRefresh = now;
        void refreshVisible();
      }
    }),
    await listen<OpenRequest>("wfx:open-path", (event) => {
      void openFromShell(event.payload);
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
  <div class="app" @contextmenu.prevent>
    <TitleBar />
    <PathBar />
    <ColumnView />
    <FooterBar />
    <SettingsPanel v-if="store.settingsOpen" />
    <ContextMenu v-if="store.menu" />
    <PromptDialog v-if="store.prompt" />
    <InfoPanel v-if="store.info" />
    <ConfirmDialog v-if="store.pendingDelete" />
  </div>
</template>
