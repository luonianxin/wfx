<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import type { Settings } from "@/types";
import {
  disableShellIntegration,
  enableShellIntegration,
  loadShellStatus,
  repairShellIntegration,
  saveSettings,
  store,
} from "@/store";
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
const shellBusy = ref(false);
const shellError = ref("");

const shell = computed(() => store.shell);
const shellStateLabel = computed(() => {
  switch (shell.value?.state) {
    case "enabled":
      return "已接管";
    case "needsRepair":
      return "需要修复";
    case "conflict":
      return "入口冲突";
    default:
      return "未启用";
  }
});

const shellActionLabel = computed(() => {
  if (shell.value?.enabled) return "恢复 Windows 资源管理器";
  if (shell.value?.state === "needsRepair") return "修复入口";
  return "设为默认";
});

async function toggleShell() {
  shellBusy.value = true;
  shellError.value = "";
  try {
    if (shell.value?.enabled) {
      await disableShellIntegration();
    } else if (shell.value?.state === "needsRepair") {
      await repairShellIntegration();
    } else {
      await enableShellIntegration();
    }
  } catch (cause) {
    shellError.value = String(cause);
  } finally {
    shellBusy.value = false;
    await loadShellStatus();
  }
}

onMounted(() => {
  void loadShellStatus();
});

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
          <span class="field-hint">
            必须以可执行文件开头，{path} 会替换为选中路径；要打开 cmd 请用「终端」按钮或
            cmd.exe /s /k pushd "{path}"
          </span>
        </label>

        <div class="field">
          <span class="field-label">默认文件浏览器</span>
          <div class="field-row shell-row">
            <span>状态：{{ shellStateLabel }}</span>
            <button class="sheet-btn" :disabled="shellBusy" @click="toggleShell()">
              {{ shellBusy ? "处理中…" : shellActionLabel }}
            </button>
          </div>
          <span v-if="shell?.registeredExe" class="field-hint">
            入口：{{ shell.registeredExe }}
          </span>
          <span v-if="shell?.message" class="field-hint">{{ shell.message }}</span>
          <ul v-if="shell?.conflicts?.length" class="field-hint">
            <li v-for="item in shell.conflicts" :key="item">{{ item }}</li>
          </ul>
          <span class="field-hint">
            仅影响当前用户：文件夹双击与 Win+E 进入 WFX；打开/另存为对话框仍由 Windows
            处理。可随时恢复。
          </span>
          <p v-if="shellError" class="field-error">{{ shellError }}</p>
        </div>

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
