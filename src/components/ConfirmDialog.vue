<script setup lang="ts">
import { onMounted, ref } from "vue";
import { cancelDelete, confirmDelete, store } from "@/store";
import Icon from "./Icon.vue";

const cancelButton = ref<HTMLButtonElement | null>(null);

onMounted(() => {
  cancelButton.value?.focus();
});
</script>

<template>
  <div class="sheet-backdrop" @click.self="cancelDelete()">
    <section class="sheet confirm-sheet" role="dialog" aria-label="删除">
      <header class="sheet-header">
        <span>移到回收站</span>
        <button class="icon-btn" title="取消 (Esc)" @click="cancelDelete()">
          <Icon name="x" :size="14" />
        </button>
      </header>

      <div class="sheet-body">
        <p class="confirm-text">
          确定把「{{ store.pendingDelete?.name }}」移到回收站吗？
        </p>
        <p class="field-hint">之后可以从回收站还原。</p>
      </div>

      <footer class="sheet-footer">
        <button ref="cancelButton" class="sheet-btn" @click="cancelDelete()">取消</button>
        <button class="sheet-btn danger" @click="confirmDelete()">移到回收站</button>
      </footer>
    </section>
  </div>
</template>
