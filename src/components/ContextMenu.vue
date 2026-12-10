<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import {
  beginCreate,
  beginRename,
  closeContextMenu,
  copyCurrent,
  copySelection,
  openTerminalHere,
  paste,
  requestDelete,
  revealCurrent,
  showProperties,
  store,
} from "@/store";

interface MenuItem {
  id?: string;
  label?: string;
  hint?: string;
  disabled?: boolean;
  separator?: boolean;
}

const root = ref<HTMLElement | null>(null);
const position = ref({ left: 0, top: 0 });

const items = computed<MenuItem[]>(() => {
  const menu = store.menu;
  if (!menu) return [];
  const hasEntry = Boolean(menu.path);
  const hasClipboard = Boolean(store.clipboard);

  if (!hasEntry) {
    return [
      { id: "new-folder", label: "新建文件夹", hint: "Ctrl+Shift+N" },
      { id: "new-file", label: "新建文件" },
      { separator: true },
      { id: "paste", label: "粘贴", hint: "Ctrl+V", disabled: !hasClipboard },
      { separator: true },
      { id: "terminal", label: "在此处打开命令提示符", hint: "Ctrl+Shift+T" },
      { id: "powershell", label: "在此处打开 PowerShell" },
      { id: "git-bash", label: "在此处打开 Git Bash" },
    ];
  }

  return [
    { id: "rename", label: "重命名", hint: "F2" },
    { id: "copy", label: "复制", hint: "Ctrl+C" },
    { id: "cut", label: "剪切", hint: "Ctrl+X" },
    {
      id: "paste-into",
      label: "粘贴到此文件夹",
      disabled: !hasClipboard || !menu.isDir,
    },
    { separator: true },
    { id: "properties", label: "属性", hint: "Alt+Enter" },
    { id: "reveal", label: "在资源管理器中显示" },
    { id: "copy-path", label: "复制路径", hint: "Ctrl+Shift+C" },
    { separator: true },
    {
      id: "terminal",
      label: menu.isDir ? "在此文件夹打开命令提示符" : "在所在文件夹打开命令提示符",
      hint: "Ctrl+Shift+T",
    },
    { id: "powershell", label: "在此处打开 PowerShell" },
    { id: "git-bash", label: "在此处打开 Git Bash" },
    { separator: true },
    { id: "delete", label: "删除", hint: "Del" },
  ];
});

watch(
  () => store.menu,
  async (value) => {
    if (!value) return;
    position.value = { left: value.x, top: value.y };
    await nextTick();
    const element = root.value;
    if (!element) return;
    const rect = element.getBoundingClientRect();
    position.value = {
      left: Math.max(8, Math.min(value.x, window.innerWidth - rect.width - 8)),
      top: Math.max(8, Math.min(value.y, window.innerHeight - rect.height - 8)),
    };
  },
  { immediate: true },
);

function run(id?: string) {
  if (!id) return;
  const menu = store.menu;
  closeContextMenu();

  switch (id) {
    case "new-folder":
      beginCreate("folder");
      break;
    case "new-file":
      beginCreate("file");
      break;
    case "rename":
      beginRename();
      break;
    case "copy":
      void copySelection(false);
      break;
    case "cut":
      void copySelection(true);
      break;
    case "paste":
      void paste();
      break;
    case "paste-into":
      if (menu?.path) void paste(menu.path);
      break;
    case "terminal":
      void openTerminalHere("cmd", menu?.path ?? undefined);
      break;
    case "powershell":
      void openTerminalHere("powershell", menu?.path ?? undefined);
      break;
    case "git-bash":
      void openTerminalHere("git-bash", menu?.path ?? undefined);
      break;
    case "properties":
      void showProperties();
      break;
    case "reveal":
      void revealCurrent();
      break;
    case "copy-path":
      void copyCurrent();
      break;
    case "delete":
      requestDelete();
      break;
  }
}

function onScroll() {
  closeContextMenu();
}

onMounted(() => {
  window.addEventListener("scroll", onScroll, true);
});

onUnmounted(() => {
  window.removeEventListener("scroll", onScroll, true);
});
</script>

<template>
  <div
    v-if="store.menu"
    class="menu-backdrop"
    @click="closeContextMenu()"
    @contextmenu.prevent="closeContextMenu()"
  />
  <div
    v-if="store.menu"
    ref="root"
    class="context-menu"
    :style="{ left: `${position.left}px`, top: `${position.top}px` }"
    @contextmenu.prevent
  >
    <template v-for="(item, index) in items" :key="index">
      <div v-if="item.separator" class="menu-separator" />
      <button
        v-else
        class="menu-item"
        :disabled="item.disabled"
        @click="run(item.id)"
      >
        <span>{{ item.label }}</span>
        <span v-if="item.hint" class="menu-hint">{{ item.hint }}</span>
      </button>
    </template>
  </div>
</template>
