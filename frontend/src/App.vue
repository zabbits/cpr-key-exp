<script setup lang="ts">
import type { KeyExpirationItem } from '@/api'
import {
  createNotification,
  ZButton,
  ZCard,
  ZConfigProvider,
  ZConfirmDialog,
  ZDialog,
  ZEmpty,
  ZFormItem,
  ZIconButton,
} from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { Clock, LoaderCircle, RefreshCw, RotateCcw } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, useId } from 'vue'
import { clearExpiration, listKeys, PluginApiError, setExpiration } from '@/api'
import { formatLocalDateTime, parseDatetimeLocal, toDatetimeLocalValue } from '@/format'

const notification = createNotification({ locale: zhHans })
const datetimeInputId = useId()

const items = ref<KeyExpirationItem[]>([])
const nextCursor = shallowRef<string | null>(null)
const serverNowMs = shallowRef(Date.now())
const loading = shallowRef(false)
const loadingMore = shallowRef(false)
const saving = shallowRef(false)
const error = shallowRef<string | null>(null)

const editingTarget = shallowRef<KeyExpirationItem | null>(null)
const dialogOpen = shallowRef(false)
const datetimeValue = shallowRef('')
const initialDatetimeValue = shallowRef('')
const validationError = shallowRef<string | null>(null)

const clearingTarget = shallowRef<KeyExpirationItem | null>(null)
const clearConfirmOpen = shallowRef(false)

const rowActionDisabled = computed(() => loading.value || loadingMore.value || saving.value)

let serverOffsetMs = 0
let requestEpoch = 0
let tickTimer: number | undefined

function syncServerNow(remoteNowMs: number) {
  serverOffsetMs = remoteNowMs - Date.now()
  serverNowMs.value = remoteNowMs
}

function tickNow() {
  serverNowMs.value = Date.now() + serverOffsetMs
}

function handleVisibilityChange() {
  if (document.visibilityState === 'visible')
    tickNow()
}

function statusInfo(item: KeyExpirationItem): { text: string, cls: string } {
  if (item.expiresAtMs === null)
    return { text: '未设置', cls: 'bg-z-fill-secondary text-z-text-secondary' }
  if (serverNowMs.value >= item.expiresAtMs)
    return { text: '已过期', cls: 'bg-z-error-container text-z-error-on-container' }
  return { text: '未过期', cls: 'bg-z-success-container text-z-success-on-container' }
}

async function refresh() {
  const epoch = ++requestEpoch
  loading.value = true
  loadingMore.value = false
  error.value = null
  try {
    const res = await listKeys({ limit: 100 })
    if (epoch !== requestEpoch)
      return
    items.value = res.items
    nextCursor.value = res.nextCursor
    syncServerNow(res.serverNowMs)
  }
  catch (cause) {
    if (epoch !== requestEpoch)
      return
    error.value = cause instanceof Error
      ? cause.message
      : '加载 Key 列表失败'
  }
  finally {
    if (epoch === requestEpoch)
      loading.value = false
  }
}

async function loadMore() {
  if (!nextCursor.value || loading.value || loadingMore.value || saving.value)
    return
  const epoch = requestEpoch
  loadingMore.value = true
  try {
    const res = await listKeys({ cursor: nextCursor.value, limit: 100 })
    if (epoch !== requestEpoch)
      return
    const seen = new Set(items.value.map(item => item.id))
    for (const item of res.items) {
      if (!seen.has(item.id))
        items.value.push(item)
    }
    nextCursor.value = res.nextCursor
    syncServerNow(res.serverNowMs)
  }
  catch (cause) {
    if (epoch !== requestEpoch)
      return
    notification.error({
      message: cause instanceof Error
        ? cause.message
        : '加载更多 Key 失败',
    })
  }
  finally {
    if (epoch === requestEpoch)
      loadingMore.value = false
  }
}

function openEdit(item: KeyExpirationItem) {
  if (rowActionDisabled.value)
    return
  tickNow()
  editingTarget.value = { ...item }
  validationError.value = null
  const initialMs = item.expiresAtMs ?? (serverNowMs.value + 7 * 86_400_000)
  const formatted = toDatetimeLocalValue(initialMs)
  datetimeValue.value = formatted
  initialDatetimeValue.value = formatted
  dialogOpen.value = true
}

function openClear(item: KeyExpirationItem) {
  if (rowActionDisabled.value)
    return
  clearingTarget.value = { ...item }
  clearConfirmOpen.value = true
}

async function handleWriteFailure(cause: unknown, fallbackMessage: string, closeDialog: () => void) {
  const isConflict = cause instanceof PluginApiError && cause.status === 409
  const isUncertain = !(cause instanceof PluginApiError) || cause.status === 504
  if (isConflict || isUncertain) {
    closeDialog()
    await refresh()
    if (isConflict) {
      notification.warning({
        message: error.value ? '过期记录已在其他位置更新，请重试刷新列表' : '过期记录已在其他位置更新，已刷新列表',
      })
    }
    else {
      notification.warning({
        message: error.value ? '写入结果待核实，请点击重试确认当前状态' : '写入结果待核实，已刷新当前状态',
      })
    }
    return
  }
  notification.error({
    message: cause instanceof Error
      ? cause.message
      : fallbackMessage,
  })
}

async function handleSave() {
  const target = editingTarget.value
  if (!target || saving.value)
    return
  if (target.expiresAtMs !== null && datetimeValue.value === initialDatetimeValue.value) {
    dialogOpen.value = false
    return
  }
  const parsed = parseDatetimeLocal(datetimeValue.value)
  if (!parsed.ok) {
    validationError.value = parsed.message
    return
  }
  validationError.value = null
  saving.value = true
  try {
    const saved = await setExpiration({
      clientKeyId: target.id,
      expiresAtMs: parsed.timestampMs,
      expectedVersion: target.version,
    })
    requestEpoch += 1
    syncServerNow(saved.serverNowMs)
    const index = items.value.findIndex(item => item.id === saved.clientKeyId)
    if (index !== -1) {
      items.value[index] = {
        ...items.value[index],
        expiresAtMs: saved.expiresAtMs,
        version: saved.version,
      }
    }
    dialogOpen.value = false
    notification.success({ message: '已保存过期时间' })
  }
  catch (cause) {
    await handleWriteFailure(cause, '保存过期时间失败', () => {
      dialogOpen.value = false
    })
  }
  finally {
    saving.value = false
  }
}

async function handleConfirmClear() {
  const target = clearingTarget.value
  if (!target || target.version === null || saving.value)
    return
  saving.value = true
  try {
    const cleared = await clearExpiration({
      clientKeyId: target.id,
      expectedVersion: target.version,
    })
    requestEpoch += 1
    syncServerNow(cleared.serverNowMs)
    const index = items.value.findIndex(item => item.id === target.id)
    if (index !== -1) {
      items.value[index] = {
        ...items.value[index],
        expiresAtMs: null,
        version: null,
      }
    }
    clearConfirmOpen.value = false
    notification.success({ message: '已清除过期记录' })
  }
  catch (cause) {
    await handleWriteFailure(cause, '清除过期记录失败', () => {
      clearConfirmOpen.value = false
    })
  }
  finally {
    saving.value = false
  }
}

onMounted(() => {
  void refresh()
  tickTimer = window.setInterval(tickNow, 30_000)
  document.addEventListener('visibilitychange', handleVisibilityChange)
})

onBeforeUnmount(() => {
  if (tickTimer !== undefined)
    window.clearInterval(tickTimer)
  document.removeEventListener('visibilitychange', handleVisibilityChange)
})
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main class="flex min-w-0 flex-col gap-3 font-sans text-z-text">
      <div class="flex items-center justify-end">
        <ZIconButton
          aria-label="刷新 Key 列表"
          :loading="loading"
          :disabled="loadingMore || saving"
          @click="refresh"
        >
          <RefreshCw class="size-4" aria-hidden="true" />
        </ZIconButton>
      </div>

      <div
        v-if="error"
        class="flex items-center justify-between gap-3 rounded-z bg-z-error-container px-4 py-3 text-z-sm text-z-error-on-container"
        role="alert"
      >
        <span>{{ error }}</span>
        <ZButton size="small" :disabled="saving" @click="refresh">
          重试
        </ZButton>
      </div>

      <ZCard v-if="!error || items.length > 0" padding="none">
        <div
          v-if="loading && items.length === 0"
          class="flex items-center justify-center gap-2 py-12 text-z-sm text-z-text-secondary"
          role="status"
        >
          <LoaderCircle class="size-4 animate-spin motion-reduce:animate-none" aria-hidden="true" />
          <span>正在加载 Client Key 列表…</span>
        </div>

        <div v-else-if="items.length === 0" class="py-10">
          <ZEmpty description="当前网关还没有 Client Key" />
        </div>

        <div v-else class="max-h-[max(240px,calc(var(--plugin-viewport-height,640px)-8rem))] overflow-auto">
          <table class="w-full min-w-[540px] border-collapse text-left text-z-sm">
            <thead class="sticky top-0 z-10 bg-(--z-card-bg)">
              <tr class="border-b border-z-border-secondary text-z-xs font-medium text-z-text-secondary">
                <th scope="col" class="px-4 py-2.5">
                  Client Key
                </th>
                <th scope="col" class="px-4 py-2.5">
                  状态
                </th>
                <th scope="col" class="px-4 py-2.5">
                  过期时间
                </th>
                <th scope="col" class="px-4 py-2.5 text-right">
                  操作
                </th>
              </tr>
            </thead>
            <tbody class="divide-y divide-z-border-secondary">
              <tr
                v-for="item in items"
                :key="item.id"
                class="transition-colors hover:bg-z-table-row-hover-bg"
              >
                <td class="px-4 py-3 align-middle">
                  <div class="flex flex-col gap-0.5">
                    <div class="flex items-center gap-2">
                      <span class="font-medium text-z-text">{{ item.name }}</span>
                      <span
                        v-if="!item.enabled"
                        class="inline-flex items-center rounded-z-sm bg-z-fill-tertiary px-1.5 py-0.5 text-z-xs text-z-text-tertiary"
                      >
                        原生已停用
                      </span>
                    </div>
                    <span class="font-mono text-z-xs text-z-text-tertiary">{{ item.id }}</span>
                  </div>
                </td>

                <td class="px-4 py-3 align-middle">
                  <span
                    class="inline-flex items-center rounded-z-sm px-2 py-0.5 text-z-xs font-medium"
                    :class="statusInfo(item).cls"
                  >
                    {{ statusInfo(item).text }}
                  </span>
                </td>

                <td class="px-4 py-3 align-middle font-mono text-z-sm">
                  <span v-if="item.expiresAtMs !== null">{{ formatLocalDateTime(item.expiresAtMs) }}</span>
                  <span v-else class="text-z-text-tertiary">—</span>
                </td>

                <td class="px-4 py-3 text-right align-middle">
                  <div class="inline-flex items-center justify-end gap-1.5">
                    <ZButton size="small" :disabled="rowActionDisabled" @click="openEdit(item)">
                      <Clock class="size-3.5" aria-hidden="true" />
                      {{ item.expiresAtMs !== null ? '修改' : '设置' }}
                    </ZButton>
                    <ZButton
                      v-if="item.expiresAtMs !== null"
                      variant="text"
                      size="small"
                      :disabled="rowActionDisabled"
                      @click="openClear(item)"
                    >
                      <RotateCcw class="size-3.5" aria-hidden="true" />
                      清除
                    </ZButton>
                  </div>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div
          v-if="nextCursor"
          class="flex justify-center border-t border-z-border-secondary px-4 py-3"
        >
          <ZButton size="small" :loading="loadingMore" :disabled="loading || saving" @click="loadMore">
            加载更多
          </ZButton>
        </div>
      </ZCard>

      <ZDialog
        v-model="dialogOpen"
        destroy-on-close
        :title="editingTarget?.expiresAtMs ? '修改过期时间' : '设置过期时间'"
        :description="editingTarget ? `${editingTarget.name}（${editingTarget.id}）` : undefined"
        width="26rem"
        :show-close="!saving"
        :close-on-click-modal="!saving"
        :close-on-press-escape="!saving"
      >
        <div class="flex flex-col gap-3">
          <ZFormItem label="过期时间">
            <input
              :id="datetimeInputId"
              v-model="datetimeValue"
              type="datetime-local"
              min="1970-01-01T00:01"
              max="9999-12-31T23:59"
              aria-label="过期时间"
              :disabled="saving"
              class="h-9 w-full rounded-z bg-z-input-bg px-3 text-z-sm text-z-text outline-none transition-shadow hover:shadow-z-input-hover focus:shadow-z-input-active disabled:opacity-60"
              @keydown.enter.prevent="handleSave"
            >
          </ZFormItem>
          <p v-if="validationError" class="m-0 text-z-xs text-z-error-text" role="alert">
            {{ validationError }}
          </p>
        </div>

        <template #footer>
          <div class="flex items-center justify-end gap-2">
            <ZButton :disabled="saving" @click="dialogOpen = false">
              取消
            </ZButton>
            <ZButton type="primary" :loading="saving" @click="handleSave">
              保存
            </ZButton>
          </div>
        </template>
      </ZDialog>

      <ZConfirmDialog
        v-model="clearConfirmOpen"
        title="清除过期记录"
        :description="clearingTarget ? `${clearingTarget.name}（${clearingTarget.id}）` : undefined"
        confirm-text="清除记录"
        :loading="saving"
        @confirm="handleConfirmClear"
      >
        <p class="m-0 text-z-sm text-z-text-secondary">
          清除后仅移除本插件记录的过期时间，不影响宿主 Key 的启用状态。
        </p>
      </ZConfirmDialog>
    </main>
  </ZConfigProvider>
</template>
