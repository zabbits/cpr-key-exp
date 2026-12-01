<script setup lang="ts">
import type { KeyExpirationItem, SetExpirationInput } from './api/types'
import { ZButton, ZCard, ZConfigProvider, ZConfirmDialog, ZIconButton, ZInput, ZSegmented } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { FlaskConical, RefreshCw, Search, ShieldAlert } from '@lucide/vue'
import { computed, shallowRef } from 'vue'
import ExpirationDialog from './components/ExpirationDialog.vue'
import KeyTable from './components/KeyTable.vue'
import { useKeyExpirations } from './composables/useKeyExpirations'

defineProps<{
  preview: boolean
}>()

const {
  filteredItems,
  counts,
  nextCursor,
  rejectStatusCode,
  serverNowMs,
  loading,
  loadingMore,
  saving,
  error,
  search,
  filter,
  refresh,
  loadMore,
  saveExpiration,
  removeExpiration,
} = useKeyExpirations()

const editingItem = shallowRef<KeyExpirationItem | null>(null)
const dialogOpen = shallowRef(false)

const clearingItem = shallowRef<KeyExpirationItem | null>(null)
const clearConfirmOpen = shallowRef(false)

const filterOptions = computed(() => [
  { label: `全部 (${counts.value.all})`, value: 'all' },
  { label: `生效中 (${counts.value.active})`, value: 'active' },
  { label: `已过期 (${counts.value.expired})`, value: 'expired' },
  { label: `不限期 (${counts.value.unlimited})`, value: 'unlimited' },
])

const hasFilter = computed(() => filter.value !== 'all' || search.value.trim().length > 0)

function openEdit(item: KeyExpirationItem) {
  editingItem.value = item
  dialogOpen.value = true
}

function openClear(item: KeyExpirationItem) {
  clearingItem.value = item
  clearConfirmOpen.value = true
}

async function handleSave(input: SetExpirationInput) {
  const ok = await saveExpiration(input)
  if (ok)
    dialogOpen.value = false
}

async function handleConfirmClear() {
  const target = clearingItem.value
  if (!target)
    return
  const ok = await removeExpiration(target)
  if (ok)
    clearConfirmOpen.value = false
}
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main
      class="flex min-w-0 flex-col gap-4 font-sans text-z-text"
      :style="{ minHeight: preview ? '100dvh' : 'inherit' }"
    >
      <div
        v-if="preview"
        class="flex shrink-0 items-center gap-2 rounded-z bg-z-warning-container px-3 py-2 text-z-sm text-z-warning-on-container"
        role="note"
      >
        <FlaskConical class="size-4 shrink-0" aria-hidden="true" />
        独立模拟预览，不代表宿主安装或集成结果
      </div>

      <div class="flex flex-wrap items-center justify-between gap-3">
        <ZSegmented v-model="filter" :options="filterOptions" />

        <div class="flex flex-wrap items-center gap-2">
          <div class="w-56">
            <ZInput
              v-model="search"
              placeholder="搜索名称、ID 或备注"
              aria-label="搜索 Client Key"
            >
              <template #prefix>
                <Search class="size-3.5 text-z-text-tertiary" aria-hidden="true" />
              </template>
            </ZInput>
          </div>

          <span
            class="inline-flex h-8 items-center gap-1.5 rounded-z bg-z-fill-secondary px-2.5 text-z-xs text-z-text-secondary"
            title="可在插件设置中修改过期拦截 HTTP 状态码"
          >
            <ShieldAlert class="size-3.5" aria-hidden="true" />
            拦截状态码 {{ rejectStatusCode }}
          </span>

          <ZIconButton
            aria-label="刷新 Key 列表"
            :loading="loading"
            @click="refresh"
          >
            <RefreshCw class="size-4" aria-hidden="true" />
          </ZIconButton>
        </div>
      </div>

      <div
        v-if="error"
        class="flex items-center justify-between gap-3 rounded-z bg-z-error-container px-4 py-3 text-z-sm text-z-error-on-container"
        role="alert"
      >
        <span>{{ error }}</span>
        <ZButton size="small" @click="refresh">
          重试
        </ZButton>
      </div>

      <ZCard padding="none">
        <KeyTable
          :items="filteredItems"
          :now-ms="serverNowMs"
          :loading="loading"
          :saving="saving"
          :has-filter="hasFilter"
          @edit="openEdit"
          @clear="openClear"
        />

        <div
          v-if="nextCursor"
          class="flex justify-center border-t border-z-border-secondary px-4 py-3"
        >
          <ZButton size="small" :loading="loadingMore" @click="loadMore">
            加载更多 Key
          </ZButton>
        </div>
      </ZCard>

      <ExpirationDialog
        v-model="dialogOpen"
        :item="editingItem"
        :now-ms="serverNowMs"
        :saving="saving"
        @save="handleSave"
      />

      <ZConfirmDialog
        v-model="clearConfirmOpen"
        title="清除过期期限"
        :description="clearingItem ? `${clearingItem.name}（${clearingItem.id}）` : undefined"
        confirm-text="清除期限"
        :loading="saving"
        @confirm="handleConfirmClear"
      >
        <p class="m-0 text-z-sm text-z-text-secondary">
          清除后该 Key 将不再受过期期限限制，若宿主原生状态为启用则会立即恢复调用
        </p>
      </ZConfirmDialog>
    </main>
  </ZConfigProvider>
</template>
