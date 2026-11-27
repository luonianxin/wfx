<script setup lang="ts">
import { winHide } from "@/lib/ipc";
import Icon from "./Icon.vue";
</script>

<template>
  <header class="titlebar">
    <div class="brand" data-tauri-drag-region>
      <span class="brand-dot" />
      <span>WFX</span>
    </div>
    <div class="titlebar-spacer" data-tauri-drag-region />
    <span class="titlebar-hint" data-tauri-drag-region>Ctrl+Alt+Space</span>
    <button class="icon-btn" title="隐藏 (Esc)" @click="winHide()">
      <Icon name="x" :size="14" />
    </button>
  </header>
</template>
