<script setup lang="ts">
import { computed } from "vue";
import { copyCurrent, currentEntry, revealCurrent, runWorkspace, store } from "@/store";
import Icon from "./Icon.vue";

const entry = computed(() => currentEntry());
</script>

<template>
  <footer class="footer">
    <div class="footer-path" :title="entry?.path ?? ''">{{ entry?.path ?? "未选择" }}</div>
    <div class="footer-status">{{ store.status }}</div>
    <div class="footer-actions">
      <button class="action-btn" :disabled="!entry" title="复制路径 (Ctrl+C)" @click="copyCurrent()">
        <Icon name="copy" :size="13" /><span>复制</span>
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
        v-if="store.settings?.workspaceCommand"
        class="action-btn"
        :disabled="!entry"
        title="打开工作区"
        @click="runWorkspace()"
      >
        <Icon name="terminal" :size="13" /><span>工作区</span>
      </button>
    </div>
  </footer>
</template>
