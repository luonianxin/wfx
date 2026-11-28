<script setup lang="ts">
import { nextTick, onMounted, ref } from "vue";
import { store, submitPrompt } from "@/store";
import Icon from "./Icon.vue";

const value = ref(store.prompt?.value ?? "");
const error = ref("");
const busy = ref(false);
const input = ref<HTMLInputElement | null>(null);

onMounted(async () => {
  await nextTick();
  input.value?.focus();
  input.value?.select();
});

function close() {
  store.prompt = null;
}

async function submit() {
  if (!store.prompt || busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    await submitPrompt(value.value);
  } catch (cause) {
    error.value = String(cause);
    input.value?.focus();
  } finally {
    busy.value = false;
  }
}

function onEnter(event: KeyboardEvent) {
  if (event.isComposing) return;
  void submit();
}
</script>

<template>
  <div class="sheet-backdrop" @click.self="close()">
    <section class="sheet prompt-sheet" role="dialog" :aria-label="store.prompt?.title">
      <header class="sheet-header">
        <span>{{ store.prompt?.title }}</span>
        <button class="icon-btn" title="关闭" @click="close()">
          <Icon name="x" :size="14" />
        </button>
      </header>

      <div class="sheet-body">
        <label class="field">
          <span class="field-label">{{ store.prompt?.label }}</span>
          <input
            ref="input"
            v-model="value"
            class="field-input"
            spellcheck="false"
            @keydown.enter.prevent="onEnter($event)"
            @keydown.esc.prevent="close()"
          />
        </label>
        <p v-if="error" class="field-error">{{ error }}</p>
      </div>

      <footer class="sheet-footer">
        <button class="sheet-btn" @click="close()">取消</button>
        <button class="sheet-btn primary" :disabled="busy" @click="submit()">
          {{ busy ? "处理中…" : "确定" }}
        </button>
      </footer>
    </section>
  </div>
</template>
