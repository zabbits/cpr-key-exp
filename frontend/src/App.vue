<script setup lang="ts">
import type { TagProps } from '@codex-proxy/ui'
import type { KeyExpirationItem } from '@/api'
import type { LocalDateTimeParts } from '@/format'
import {
  createNotification,
  ZButton,
  ZCard,
  ZConfigProvider,
  ZEmpty,
  ZScrollbar,
  ZTag,
} from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { CalendarClock, KeyRound, RotateCcw } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { clearExpiration, listKeys, PluginApiError, setExpiration } from '@/api'
import InlineDateTimePicker from '@/components/InlineDateTimePicker.vue'
import {
  addDaysEndOfDay,
  formatDateTime,
  formatLocalParts,
  formatRelativeDeadline,
  resolveLocalDateTime,
  toLocalDateTimeParts,
} from '@/format'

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
const draftParts = ref<LocalDateTimeParts | null>(null)
const draftDirty = shallowRef(false)
const validationError = shallowRef<string | null>(null)

const clearingTarget = shallowRef<KeyExpirationItem | null>(null)

const cardElements = new Map<string, HTMLElement>()

const rowActionDisabled = computed(() => loading.value || loadingMore.value || saving.value)

let serverOffsetMs = 0
let requestEpoch = 0
let tickTimer: number | undefined

function setCardElement(keyRef: string, element: unknown) {
  if (element instanceof HTMLElement)
    cardElements.set(keyRef, element)
  else
    cardElements.delete(keyRef)
}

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

function handleGlobalKeydown(event: KeyboardEvent) {
  if (event.key !== 'Escape' || saving.value)
    return
  if (editingTarget.value) {
    event.preventDefault()
    cancelEdit()
  }
  else if (clearingTarget.value) {
    event.preventDefault()
    cancelClear()
  }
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

function isEditing(item: KeyExpirationItem): boolean {
  return editingTarget.value?.keyRef === item.keyRef && draftParts.value !== null
}

function isClearing(item: KeyExpirationItem): boolean {
  return clearingTarget.value?.keyRef === item.keyRef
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

function scrollCardIntoView(keyRef: string) {
  void nextTick(() => {
    const element = cardElements.get(keyRef)
    if (!element)
      return
    const prefersReducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    element.scrollIntoView({
      block: 'nearest',
      behavior: prefersReducedMotion ? 'auto' : 'smooth',
    })
  })
}

function openEdit(item: KeyExpirationItem) {
  if (rowActionDisabled.value)
    return
  tickNow()
  clearingTarget.value = null
  editingTarget.value = { ...item }
  validationError.value = null
  draftDirty.value = false
  draftParts.value = item.expiresAtMs !== null
    ? toLocalDateTimeParts(item.expiresAtMs)
    : addDaysEndOfDay(serverNowMs.value, 30)
  scrollCardIntoView(item.keyRef)
}

function cancelEdit() {
  if (saving.value)
    return
  editingTarget.value = null
  draftParts.value = null
  draftDirty.value = false
  validationError.value = null
}

function handleDraftChange(next: LocalDateTimeParts) {
  draftParts.value = next
  draftDirty.value = true
  validationError.value = null
}

function requestClear(item: KeyExpirationItem) {
  if (rowActionDisabled.value)
    return
  cancelEdit()
  clearingTarget.value = { ...item }
}

function cancelClear() {
  if (saving.value)
    return
  clearingTarget.value = null
}

async function handleWriteFailure(cause: unknown, fallbackMessage: string, resetState: () => void) {
  const isConflict = cause instanceof PluginApiError && cause.status === 409
  const isUncertain = !(cause instanceof PluginApiError) || cause.status === 504
  if (isConflict || isUncertain) {
    resetState()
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
  const currentDraft = draftParts.value
  if (!target || !currentDraft || saving.value)
    return

  if (target.expiresAtMs !== null && !draftDirty.value) {
    cancelEdit()
    return
  }

  const resolved = resolveLocalDateTime(currentDraft)
  if (!resolved.ok) {
    validationError.value = resolved.message
    return
  }

  if (target.expiresAtMs !== null && resolved.timestampMs === target.expiresAtMs) {
    cancelEdit()
    return
  }

  validationError.value = null
  saving.value = true
  try {
    const saved = await setExpiration({
      keyRef: target.keyRef,
      expiresAtMs: resolved.timestampMs,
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
    editingTarget.value = null
    draftParts.value = null
    draftDirty.value = false
    notification.success({ message: '已保存到期时间' })
  }
  catch (cause) {
    await handleWriteFailure(cause, '保存到期时间失败', () => {
      editingTarget.value = null
      draftParts.value = null
      draftDirty.value = false
      validationError.value = null
    })
  }
  finally {
    saving.value = false
  }
}

async function confirmClear() {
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
    clearingTarget.value = null
    notification.success({ message: '已清除到期时间' })
  }
  catch (cause) {
    await handleWriteFailure(cause, '清除到期时间失败', () => {
      clearingTarget.value = null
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
  window.addEventListener('keydown', handleGlobalKeydown)
})

onBeforeUnmount(() => {
  if (tickTimer !== undefined)
    window.clearInterval(tickTimer)
  document.removeEventListener('visibilitychange', handleVisibilityChange)
  window.removeEventListener('keydown', handleGlobalKeydown)
})
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main class="flex min-w-0 flex-col gap-3 font-sans text-z-text">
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
          surface="none"
          class="py-12"
        />

        <ZScrollbar
          v-else
          max-height="max(320px, calc(var(--plugin-viewport-height, 640px) - 1rem))"
          class="-m-1"
        >
          <ul
            class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(min(100%,21rem),1fr))] items-start gap-4 p-1"
            aria-label="Client Key"
          >
            <li
              v-for="item in items"
              :key="item.keyRef"
              :ref="el => setCardElement(item.keyRef, el)"
              class="min-w-0"
            >
              <ZCard
                as="article"
                padding="none"
                class="transition-[transform,box-shadow] duration-200 ease-out motion-reduce:transition-none"
                :class="isEditing(item)
                  ? 'ring-1 ring-z-primary/35 shadow-z-secondary'
                  : 'hover:-translate-y-0.5 hover:shadow-z-secondary motion-reduce:hover:translate-y-0'"
              >
                <div class="flex flex-col gap-4 p-5">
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

                  <template v-if="isEditing(item) && draftParts">
                    <InlineDateTimePicker
                      :model-value="draftParts"
                      :now-ms="serverNowMs"
                      :disabled="saving"
                      @update:model-value="handleDraftChange"
                      @submit="handleSave"
                    />

                    <p v-if="validationError" class="m-0 text-z-xs text-z-error-text" role="alert">
                      {{ validationError }}
                    </p>

                    <div class="flex items-center justify-between gap-2 pt-0.5">
                      <span class="truncate font-mono text-z-xs font-medium text-z-text-secondary tabular-nums">
                        {{ formatLocalParts(draftParts) }}
                      </span>
                      <div class="flex shrink-0 items-center gap-1.5">
                        <ZButton size="small" :disabled="saving" @click="cancelEdit">
                          取消
                        </ZButton>
                        <ZButton size="small" type="primary" :loading="saving" @click="handleSave">
                          保存
                        </ZButton>
                      </div>
                    </div>
                  </template>

                  <template v-else>
                    <button
                      type="button"
                      :disabled="rowActionDisabled"
                      class="w-full cursor-pointer rounded-z-lg border-0 px-3.5 py-3 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-60"
                      :class="isExpired(item)
                        ? 'bg-z-error-container/50 hover:bg-z-error-container/70'
                        : 'bg-z-fill-alter hover:bg-z-fill-tertiary/80'"
                      @click="openEdit(item)"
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
                    </button>

                    <div v-if="isClearing(item)" class="flex items-center justify-between gap-2 pt-0.5">
                      <span class="text-z-xs font-medium text-z-error-text">
                        确认清除到期时间？
                      </span>
                      <div class="flex shrink-0 items-center gap-1.5">
                        <ZButton size="small" variant="text" :disabled="saving" @click="cancelClear">
                          取消
                        </ZButton>
                        <ZButton size="small" type="danger" variant="plain" :loading="saving" @click="confirmClear">
                          确认清除
                        </ZButton>
                      </div>
                    </div>

                    <div v-else class="flex items-center justify-between gap-2 pt-0.5">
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
                        @click="requestClear(item)"
                      >
                        <RotateCcw class="size-3.5" aria-hidden="true" />
                        清除
                      </ZButton>
                    </div>
                  </template>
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
    </main>
  </ZConfigProvider>
</template>
