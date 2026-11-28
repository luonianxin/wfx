<script setup lang="ts">
import { computed } from "vue";
import { closeInfo, copyCurrent, openSystemProperties, store } from "@/store";
import { formatSize, formatTime } from "@/lib/format";
import Icon from "./Icon.vue";

const info = computed(() => store.info);

const typeLabel = computed(() => (info.value?.isDir ? "文件夹" : "文件"));

const sizeLabel = computed(() => {
  const value = info.value;
  if (!value) return "";
  if (value.isDir) return "—（文件夹）";
  return `${formatSize(value.size)}（${value.size.toLocaleString()} 字节）`;
});

const attributes = computed(() => {
  const value = info.value;
  if (!value) return [];
  const flags: string[] = [];
  if (value.readonly) flags.push("只读");
  if (value.hidden) flags.push("隐藏");
  if (value.system) flags.push("系统");
  if (value.archive) flags.push("存档");
  return flags;
});
</script>

<template>
  <div class="sheet-backdrop" @click.self="closeInfo()">
    <section class="sheet info-sheet" role="dialog" aria-label="属性">
      <header class="sheet-header">
        <span>属性</span>
        <button class="icon-btn" title="关闭 (Esc)" @click="closeInfo()">
          <Icon name="x" :size="14" />
        </button>
      </header>

      <div class="sheet-body">
        <div class="info-name">
          <Icon :name="info?.isDir ? 'folder' : 'file'" :size="16" />
          <span :title="info?.path">{{ info?.name }}</span>
        </div>

        <dl class="info-list">
          <dt>类型</dt>
          <dd>{{ typeLabel }}</dd>
          <dt>位置</dt>
          <dd class="info-path" :title="info?.path">{{ info?.path }}</dd>
          <dt>大小</dt>
          <dd>{{ sizeLabel }}</dd>
          <dt>修改时间</dt>
          <dd>{{ formatTime(info?.modified ?? null) || "—" }}</dd>
          <dt>创建时间</dt>
          <dd>{{ formatTime(info?.created ?? null) || "—" }}</dd>
          <dt>访问时间</dt>
          <dd>{{ formatTime(info?.accessed ?? null) || "—" }}</dd>
          <dt>属性</dt>
          <dd>{{ attributes.length ? attributes.join(" · ") : "—" }}</dd>
        </dl>
      </div>

      <footer class="sheet-footer">
        <button class="sheet-btn" @click="openSystemProperties()">系统属性…</button>
        <button class="sheet-btn" @click="copyCurrent()">复制路径</button>
        <button class="sheet-btn primary" @click="closeInfo()">关闭</button>
      </footer>
    </section>
  </div>
</template>
