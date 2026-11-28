<script setup lang="ts">
import { computed } from "vue";
import type { Entry } from "@/types";
import { iconFor } from "@/lib/icons";
import Icon from "./Icon.vue";

const props = defineProps<{
  entry: Entry;
  selected: boolean;
  prefix: string;
}>();

const emit = defineEmits<{
  select: [];
  open: [];
  menu: [event: MouseEvent];
}>();

const icon = computed(() => iconFor(props.entry));

const highlight = computed(() => {
  const needle = props.prefix.trim();
  if (!needle) return "";
  return props.entry.name.toLowerCase().startsWith(needle.toLowerCase())
    ? props.entry.name.slice(0, needle.length)
    : "";
});
</script>

<template>
  <button
    class="row"
    :class="{ selected }"
    :title="entry.path"
    @click="emit('select')"
    @dblclick="emit('open')"
    @contextmenu.prevent.stop="emit('menu', $event)"
  >
    <Icon :name="icon" :size="15" class="row-icon" />
    <span class="row-name">
      <mark v-if="highlight">{{ highlight }}</mark>{{ entry.name.slice(highlight.length) }}
    </span>
    <span v-if="entry.isHidden" class="row-badge">隐藏</span>
  </button>
</template>
