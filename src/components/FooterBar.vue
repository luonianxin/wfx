<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { EntryStat } from "@/types";
import {
  copyCurrent,
  currentEntry,
  openTerminalHere,
  requestDelete,
  revealCurrent,
  runWorkspace,
  store,
} from "@/store";
import { statEntry } from "@/lib/ipc";
import { formatDetail } from "@/lib/format";
import Icon from "./Icon.vue";

const entry = computed(() => currentEntry());
const stat = ref<EntryStat | null>(null);
let statSequence = 0;

watch(
  entry,
  async (value) => {
    const id = ++statSequence;
    stat.value = null;
    if (!value) return;
    try {
      const result = await statEntry(value.path);
      if (id === statSequence) stat.value = result;
    } catch {
      // A file may disappear between listing and stat; the row simply shows no detail.
    }
  },
  { immediate: true },
);

const detail = computed(() =>
  entry.value ? formatDetail(entry.value.isDir, stat.value) : "",
);
</script>

<template>
  <footer class="footer">
    <div class="footer-path" :title="entry?.path ?? ''">{{ entry?.path ?? "未选择" }}</div>
    <div class="footer-detail">{{ detail }}</div>
    <div class="footer-status">{{ store.status }}</div>
    <div class="footer-actions">
      <button
        class="action-btn"
        :disabled="!entry"
        title="复制路径 (Ctrl+Shift+C)"
        @click="copyCurrent()"
      >
        <Icon name="copy" :size="13" /><span>复制路径</span>
      </button>
      <button
        class="action-btn"
        :disabled="!entry"
        title="在资源管理器中显示 (Ctrl+Enter)"
        @click="revealCurrent()"
      >
        <Icon name="external" :size="13" /><span>定位</span>
      </button>
      <button
        class="action-btn"
        title="在此处打开命令提示符 (Ctrl+Shift+T)"
        @click="openTerminalHere('cmd')"
      >
        <Icon name="terminal" :size="13" /><span>终端</span>
      </button>
      <button
        v-if="store.settings?.workspaceCommand"
        class="action-btn"
        :disabled="!entry"
        title="打开工作区"
        @click="runWorkspace()"
      >
        <Icon name="terminal" :size="13" /><span>工作区</span>
      </button>
      <button
        class="action-btn danger"
        :disabled="!entry"
        title="移到回收站 (Delete)"
        @click="requestDelete()"
      >
        <Icon name="trash" :size="13" /><span>删除</span>
      </button>
    </div>
  </footer>
</template>
