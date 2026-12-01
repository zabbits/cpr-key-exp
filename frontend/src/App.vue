<script setup lang="ts">
import type { DatePickerShortcut, DatePickerValue, TagProps } from '@codex-proxy/ui'
import type { KeyExpirationItem } from '@/api'
import {
  createNotification,
  ZButton,
  ZCard,
  ZConfigProvider,
  ZConfirmDialog,
  ZDatePicker,
  ZDialog,
  ZEmpty,
  ZFormItem,
  ZIconButton,
  ZScrollbar,
  ZTag,
} from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { CalendarClock, KeyRound, RefreshCw, RotateCcw } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { clearExpiration, listKeys, PluginApiError, setExpiration } from '@/api'
import { formatDateTime, formatRelativeDeadline, MAX_TIMESTAMP_MS, validateExpirationDate } from '@/format'

const DAY_MS = 86_400_000
const MINUTE_MS = 60_000
const SKELETON_CARD_COUNT = 3

const notification = createNotification({ locale: zhHans })

const items = ref<KeyExpirationItem[]>([])
const nextCursor = shallowRef<string | null>(null)
const serverNowMs = shallowRef(Date.now())
const loading = shallowRef(false)
const loadingMore = shallowRef(false)
const saving = shallowRef(false)
const error = shallowRef<string | null>(null)

const editingTarget = shallowRef<KeyExpirationItem | null>(null)
const dialogOpen = shallowRef(false)
const selectedDate = shallowRef<Date | null>(null)
const validationError = shallowRef<string | null>(null)

const clearingTarget = shallowRef<KeyExpirationItem | null>(null)
const clearConfirmOpen = shallowRef(false)

const rowActionDisabled = computed(() => loading.value || loadingMore.value || saving.value)

const configuredCount = computed(() => items.value.filter(item => item.expiresAtMs !== null).length)
const expiredCount = computed(() => items.value.filter(item => isExpired(item)).length)

const selectedPreview = computed(() => {
  const checked = validateExpirationDate(selectedDate.value)
  if (!checked.ok)
    return null
  const relative = formatRelativeDeadline(checked.timestampMs, serverNowMs.value)
  return {
    expired: checked.timestampMs <= serverNowMs.value,
    text: checked.timestampMs <= serverNowMs.value
      ? `该时间早于当前时间（${relative}），保存后将标记为已过期`
      : `距离到期：${relative}`,
  }
})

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

function isExpired(item: KeyExpirationItem): boolean {
  return item.expiresAtMs !== null && serverNowMs.value >= item.expiresAtMs
}

function statusMeta(item: KeyExpirationItem): { label: string, type: NonNullable<TagProps['type']> } {
  if (item.expiresAtMs === null)
    return { label: '未设置', type: 'default' }
  if (isExpired(item))
    return { label: '已过期', type: 'danger' }
  return { label: '未过期', type: 'success' }
}

function futureDate(days: number): Date {
  tickNow()
  const rounded = Math.ceil((serverNowMs.value + days * DAY_MS) / MINUTE_MS) * MINUTE_MS
  return new Date(Math.min(rounded, MAX_TIMESTAMP_MS))
}

const dateShortcuts: DatePickerShortcut[] = [
  {
    text: '7 天后',
    value: () => futureDate(7),
  },
  {
    text: '30 天后',
    value: () => futureDate(30),
  },
  {
    text: '90 天后',
    value: () => futureDate(90),
  },
  {
    text: '1 年后',
    value: () => futureDate(365),
  },
]

function isDisabledDate(date: Date): boolean {
  return date.getFullYear() < 1970 || date.getTime() > MAX_TIMESTAMP_MS
}

function handleDateChange(value: DatePickerValue) {
  validationError.value = null
  selectedDate.value = value instanceof Date && Number.isFinite(value.getTime())
    ? value
    : null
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
    const seen = new Set(items.value.map(item => item.keyRef))
    for (const item of res.items) {
      if (!seen.has(item.keyRef))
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
  selectedDate.value = item.expiresAtMs !== null
    ? new Date(item.expiresAtMs)
    : futureDate(7)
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
      const isSessionStale = cause.message.includes('会话')
      notification.warning({
        message: error.value
          ? (isSessionStale ? '列表会话已更新，请重试刷新列表' : '到期记录已在其他位置更新，请重试刷新列表')
          : (isSessionStale ? '列表会话已更新，已重新加载列表' : '到期记录已在其他位置更新，已刷新列表'),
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

  const checked = validateExpirationDate(selectedDate.value)
  if (!checked.ok) {
    validationError.value = checked.message
    return
  }

  if (target.expiresAtMs !== null && checked.timestampMs === target.expiresAtMs) {
    dialogOpen.value = false
    return
  }

  validationError.value = null
  saving.value = true
  try {
    const saved = await setExpiration({
      keyRef: target.keyRef,
      expiresAtMs: checked.timestampMs,
      expectedVersion: target.version,
    })
    requestEpoch += 1
    syncServerNow(saved.serverNowMs)
    const index = items.value.findIndex(item => item.keyRef === saved.keyRef)
    if (index !== -1) {
      items.value[index] = {
        ...items.value[index],
        expiresAtMs: saved.expiresAtMs,
        version: saved.version,
      }
    }
    dialogOpen.value = false
    notification.success({ message: '已保存到期时间' })
  }
  catch (cause) {
    await handleWriteFailure(cause, '保存到期时间失败', () => {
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
      keyRef: target.keyRef,
      expectedVersion: target.version,
    })
    requestEpoch += 1
    syncServerNow(cleared.serverNowMs)
    const index = items.value.findIndex(item => item.keyRef === cleared.keyRef)
    if (index !== -1) {
      items.value[index] = {
        ...items.value[index],
        expiresAtMs: null,
        version: null,
      }
    }
    clearConfirmOpen.value = false
    notification.success({ message: '已清除到期时间' })
  }
  catch (cause) {
    await handleWriteFailure(cause, '清除到期时间失败', () => {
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
      <div class="flex min-h-8 items-center justify-between gap-3">
        <p
          v-if="items.length > 0"
          class="m-0 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-z-xs text-z-text-secondary tabular-nums"
        >
          <span>{{ nextCursor ? `已加载 ${items.length} 个 Key` : `${items.length} 个 Key` }}</span>
          <template v-if="configuredCount > 0">
            <span aria-hidden="true" class="text-z-text-quaternary">·</span>
            <span>{{ configuredCount }} 个已设期限</span>
          </template>
          <template v-if="expiredCount > 0">
            <span aria-hidden="true" class="text-z-text-quaternary">·</span>
            <span class="font-medium text-z-error-text">{{ expiredCount }} 个已过期</span>
          </template>
        </p>
        <div v-else />

        <ZIconButton
          variant="solid"
          size="small"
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
        class="flex items-center justify-between gap-3 rounded-z-lg bg-z-error-container px-4 py-3 text-z-sm text-z-error-on-container"
        role="alert"
      >
        <span>{{ error }}</span>
        <ZButton size="small" :disabled="saving" @click="refresh">
          重试
        </ZButton>
      </div>

      <template v-if="!error || items.length > 0">
        <div
          v-if="loading && items.length === 0"
          class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,21rem),1fr))] gap-4"
          role="status"
          aria-label="正在加载 Client Key"
          aria-busy="true"
        >
          <ZCard
            v-for="index in SKELETON_CARD_COUNT"
            :key="index"
            padding="none"
          >
            <div class="flex flex-col gap-4 p-5">
              <div class="flex items-start justify-between gap-3">
                <div class="flex flex-1 flex-col gap-2">
                  <div class="h-4 w-32 rounded-z-sm bg-z-fill-tertiary animate-z-skeleton motion-reduce:animate-none" />
                  <div class="h-3 w-24 rounded-z-sm bg-z-fill-tertiary animate-z-skeleton motion-reduce:animate-none" />
                </div>
                <div class="h-5 w-14 rounded-full bg-z-fill-tertiary animate-z-skeleton motion-reduce:animate-none" />
              </div>
              <div class="h-16 rounded-z-lg bg-z-fill-alter animate-z-skeleton motion-reduce:animate-none" />
              <div class="h-7 w-24 rounded-z bg-z-fill-tertiary animate-z-skeleton motion-reduce:animate-none" />
            </div>
          </ZCard>
        </div>

        <ZEmpty
          v-else-if="items.length === 0"
          :icon="KeyRound"
          title="暂无 Client Key"
          description="当前网关还没有已创建的 Client Key"
          surface="none"
          class="py-12"
        />

        <ZScrollbar
          v-else
          max-height="max(320px, calc(var(--plugin-viewport-height, 640px) - 5.5rem))"
          class="-m-1"
        >
          <ul
            class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(min(100%,21rem),1fr))] gap-4 p-1"
            aria-label="Client Key 到期记录"
          >
            <li v-for="item in items" :key="item.keyRef" class="min-w-0">
              <ZCard
                as="article"
                padding="none"
                class="h-full transition-[transform,box-shadow] duration-200 ease-out hover:-translate-y-0.5 hover:shadow-z-secondary motion-reduce:transition-none motion-reduce:hover:translate-y-0"
              >
                <div class="flex h-full flex-col justify-between gap-4 p-5">
                  <div class="flex items-start justify-between gap-3">
                    <div class="min-w-0 flex-1">
                      <h2
                        class="m-0 truncate text-[16px] leading-[1.3] font-heavy tracking-[-0.015em] text-z-text"
                        :title="item.name"
                      >
                        {{ item.name }}
                      </h2>
                      <p class="mt-1 mb-0 truncate font-mono text-z-xs tracking-[0.02em] text-z-text-tertiary">
                        {{ item.maskedId }}
                      </p>
                    </div>

                    <div class="flex shrink-0 flex-wrap items-center justify-end gap-1.5">
                      <ZTag round size="small" :type="statusMeta(item).type">
                        {{ statusMeta(item).label }}
                      </ZTag>
                      <ZTag v-if="!item.enabled" round size="small" type="default">
                        已停用
                      </ZTag>
                    </div>
                  </div>

                  <div
                    class="rounded-z-lg px-3.5 py-3"
                    :class="isExpired(item) ? 'bg-z-error-container/50' : 'bg-z-fill-alter'"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span class="text-[11px] leading-none font-medium tracking-[0.02em] text-z-text-tertiary">
                        到期时间
                      </span>
                      <span
                        v-if="item.expiresAtMs !== null"
                        class="text-[11px] leading-none font-medium tabular-nums"
                        :class="isExpired(item) ? 'text-z-error-text' : 'text-z-text-secondary'"
                      >
                        {{ formatRelativeDeadline(item.expiresAtMs, serverNowMs) }}
                      </span>
                    </div>

                    <p
                      v-if="item.expiresAtMs !== null"
                      class="mt-1.5 mb-0 text-[15px] leading-[1.35] font-heavy tracking-[-0.01em] tabular-nums"
                      :class="isExpired(item) ? 'text-z-error-text' : 'text-z-text'"
                    >
                      {{ formatDateTime(item.expiresAtMs) }}
                    </p>
                    <p
                      v-else
                      class="mt-1.5 mb-0 text-z-sm leading-[1.4] text-z-text-tertiary"
                    >
                      暂未设置到期时间
                    </p>
                  </div>

                  <div class="flex items-center justify-between gap-2 pt-0.5">
                    <ZButton
                      size="small"
                      :type="item.expiresAtMs === null ? 'primary' : 'default'"
                      :variant="item.expiresAtMs === null ? 'plain' : 'solid'"
                      :disabled="rowActionDisabled"
                      @click="openEdit(item)"
                    >
                      <CalendarClock class="size-3.5" aria-hidden="true" />
                      {{ item.expiresAtMs !== null ? '调整时间' : '设置到期时间' }}
                    </ZButton>

                    <ZButton
                      v-if="item.expiresAtMs !== null"
                      size="small"
                      variant="text"
                      type="danger"
                      :disabled="rowActionDisabled"
                      @click="openClear(item)"
                    >
                      <RotateCcw class="size-3.5" aria-hidden="true" />
                      清除
                    </ZButton>
                  </div>
                </div>
              </ZCard>
            </li>
          </ul>

          <div v-if="nextCursor" class="flex justify-center pt-5 pb-2">
            <ZButton size="small" :loading="loadingMore" :disabled="loading || saving" @click="loadMore">
              加载更多
            </ZButton>
          </div>
        </ZScrollbar>
      </template>

      <ZDialog
        v-model="dialogOpen"
        destroy-on-close
        :title="editingTarget?.expiresAtMs != null ? '调整到期时间' : '设置到期时间'"
        :description="editingTarget ? `${editingTarget.name} · ${editingTarget.maskedId}` : undefined"
        width="26rem"
        :show-close="!saving"
        :close-on-click-modal="!saving"
        :close-on-press-escape="!saving"
      >
        <div class="flex flex-col gap-3">
          <ZFormItem label="到期时间">
            <ZDatePicker
              :model-value="selectedDate"
              type="datetime"
              class="w-full"
              :clearable="false"
              :automatic-dropdown="false"
              :disabled="saving"
              :disabled-date="isDisabledDate"
              :shortcuts="dateShortcuts"
              placeholder="选择到期日期与时间"
              aria-label="到期时间"
              @update:model-value="handleDateChange"
            />
          </ZFormItem>

          <p v-if="validationError" class="m-0 text-z-xs text-z-error-text" role="alert">
            {{ validationError }}
          </p>
          <p
            v-else-if="selectedPreview"
            class="m-0 text-z-xs tabular-nums"
            :class="selectedPreview.expired ? 'text-z-error-text' : 'text-z-text-secondary'"
          >
            {{ selectedPreview.text }}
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
        destructive
        title="清除到期时间"
        :description="clearingTarget ? `${clearingTarget.name} · ${clearingTarget.maskedId}` : undefined"
        confirm-text="清除"
        :loading="saving"
        @confirm="handleConfirmClear"
      >
        <p
          v-if="clearingTarget?.expiresAtMs != null"
          class="m-0 text-z-sm text-z-text-secondary"
        >
          将移除当前记录的到期时间（<span class="font-medium text-z-text tabular-nums">{{ formatDateTime(clearingTarget.expiresAtMs) }}</span>），不影响该 Key 在网关中的状态。
        </p>
      </ZConfirmDialog>
    </main>
  </ZConfigProvider>
</template>
