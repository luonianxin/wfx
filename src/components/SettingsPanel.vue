<script setup lang="ts">
import { reactive, ref } from "vue";
import type { Settings } from "@/types";
import { saveSettings, store } from "@/store";
import Icon from "./Icon.vue";

const defaults: Settings = {
  hotkey: "Ctrl+Alt+Space",
  showHidden: false,
  includeFiles: true,
  hideOnBlur: false,
  lastDir: null,
  workspaceCommand: "",
};

const draft = reactive<Settings>({ ...defaults, ...(store.settings ?? {}) });
const saving = ref(false);
const error = ref("");

async function submit() {
  error.value = "";
  saving.value = true;
  try {
    await saveSettings({
      ...draft,
      lastDir: store.settings?.lastDir ?? draft.lastDir,
    });
    store.settingsOpen = false;
  } catch (cause) {
    error.value = String(cause);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="sheet-backdrop" @click.self="store.settingsOpen = false">
    <section class="sheet" role="dialog" aria-label="设置">
      <header class="sheet-header">
        <span>设置</span>
        <button class="icon-btn" title="关闭" @click="store.settingsOpen = false">
          <Icon name="x" :size="14" />
        </button>
      </header>

      <div class="sheet-body">
        <label class="field">
          <span class="field-label">呼出热键</span>
          <input
            v-model="draft.hotkey"
            class="field-input"
            spellcheck="false"
            placeholder="Ctrl+Alt+Space"
          />
          <span class="field-hint">例如 Ctrl+Alt+Space、Ctrl+Shift+F</span>
        </label>

        <label class="field-row">
          <input v-model="draft.hideOnBlur" type="checkbox" />
          <span>失焦时自动隐藏</span>
        </label>
        <label class="field-row">
          <input v-model="draft.showHidden" type="checkbox" />
          <span>显示隐藏文件</span>
        </label>
        <label class="field-row">
          <input v-model="draft.includeFiles" type="checkbox" />
          <span>列出文件（关闭后只显示文件夹）</span>
        </label>

        <label class="field">
          <span class="field-label">打开工作区命令</span>
          <input
            v-model="draft.workspaceCommand"
            class="field-input"
            spellcheck="false"
            placeholder='code "{path}"'
          />
          <span class="field-hint">占位符 {path} 会替换为选中路径，不经过 shell</span>
        </label>

        <p v-if="error" class="field-error">{{ error }}</p>
      </div>

      <footer class="sheet-footer">
        <button class="sheet-btn" @click="store.settingsOpen = false">取消</button>
        <button class="sheet-btn primary" :disabled="saving" @click="submit()">
          {{ saving ? "保存中…" : "保存" }}
        </button>
      </footer>
    </section>
  </div>
</template>
