import type { ExpirationStatus, KeyExpirationItem, SetExpirationInput } from '@/api/types'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { clearKeyExpiration, listKeyExpirations, setKeyExpiration } from '@/api/modules/expirations'
import { PluginApiError } from '@/api/request'
import { notification } from '@/utils/notification'

export type StatusFilter = 'all' | ExpirationStatus

export function useKeyExpirations() {
  const items = ref<KeyExpirationItem[]>([])
  const nextCursor = shallowRef<string | null>(null)
  const rejectStatusCode = shallowRef<number>(403)
  const serverNowMs = shallowRef<number>(Date.now())
  const loading = shallowRef(false)
  const loadingMore = shallowRef(false)
  const saving = shallowRef(false)
  const error = shallowRef<string | null>(null)

  const search = shallowRef('')
  const filter = shallowRef<StatusFilter>('all')

  let tickTimer: number | undefined

  function computeStatus(item: KeyExpirationItem, currentMs: number): ExpirationStatus {
    if (item.expiresAtMs === null)
      return 'unlimited'
    return currentMs >= item.expiresAtMs
      ? 'expired'
      : 'active'
  }

  const liveItems = computed<KeyExpirationItem[]>(() => {
    const now = serverNowMs.value
    return items.value.map(item => ({
      ...item,
      status: computeStatus(item, now),
    }))
  })

  const counts = computed(() => {
    let active = 0
    let expired = 0
    let unlimited = 0
    for (const item of liveItems.value) {
      if (item.status === 'active')
        active += 1
      else if (item.status === 'expired')
        expired += 1
      else
        unlimited += 1
    }
    return {
      all: liveItems.value.length,
      active,
      expired,
      unlimited,
    }
  })

  const filteredItems = computed(() => {
    const keyword = search.value.trim().toLowerCase()
    return liveItems.value.filter((item) => {
      if (filter.value !== 'all' && item.status !== filter.value)
        return false
      if (!keyword)
        return true
      return item.name.toLowerCase().includes(keyword)
        || item.id.toLowerCase().includes(keyword)
        || (item.note?.toLowerCase().includes(keyword) ?? false)
    })
  })

  async function refresh() {
    loading.value = true
    error.value = null
    try {
      const response = await listKeyExpirations({ limit: 100 })
      items.value = response.items
      nextCursor.value = response.nextCursor
      rejectStatusCode.value = response.rejectStatusCode
      serverNowMs.value = response.serverNowMs
    }
    catch (cause) {
      error.value = cause instanceof Error
        ? cause.message
        : '加载 Key 列表失败'
    }
    finally {
      loading.value = false
    }
  }

  async function loadMore() {
    if (!nextCursor.value || loadingMore.value)
      return
    loadingMore.value = true
    try {
      const response = await listKeyExpirations({
        cursor: nextCursor.value,
        limit: 100,
      })
      const existing = new Set(items.value.map(item => item.id))
      for (const item of response.items) {
        if (!existing.has(item.id))
          items.value.push(item)
      }
      nextCursor.value = response.nextCursor
      serverNowMs.value = response.serverNowMs
    }
    catch (cause) {
      const message = cause instanceof Error
        ? cause.message
        : '加载更多 Key 失败'
      notification.error({ message })
    }
    finally {
      loadingMore.value = false
    }
  }

  async function saveExpiration(input: SetExpirationInput): Promise<boolean> {
    saving.value = true
    try {
      const saved = await setKeyExpiration(input)
      serverNowMs.value = saved.serverNowMs
      const index = items.value.findIndex(item => item.id === saved.clientKeyId)
      if (index !== -1) {
        items.value[index] = {
          ...items.value[index],
          status: saved.status,
          expiresAtMs: saved.expiresAtMs,
          expiresAtIso: saved.expiresAtIso,
          note: saved.note,
          updatedAtMs: saved.updatedAtMs,
          version: saved.version,
        }
      }
      notification.success({ message: '已保存过期期限' })
      return true
    }
    catch (cause) {
      if (cause instanceof PluginApiError && cause.status === 409) {
        notification.warning({ message: cause.message })
        await refresh()
        return false
      }
      const message = cause instanceof Error
        ? cause.message
        : '保存过期期限失败'
      notification.error({ message })
      return false
    }
    finally {
      saving.value = false
    }
  }

  async function removeExpiration(item: KeyExpirationItem): Promise<boolean> {
    if (item.version === null)
      return true
    saving.value = true
    try {
      const cleared = await clearKeyExpiration({
        clientKeyId: item.id,
        expectedVersion: item.version,
      })
      serverNowMs.value = cleared.serverNowMs
      const index = items.value.findIndex(entry => entry.id === item.id)
      if (index !== -1) {
        items.value[index] = {
          ...items.value[index],
          status: 'unlimited',
          expiresAtMs: null,
          expiresAtIso: null,
          note: null,
          updatedAtMs: null,
          version: null,
        }
      }
      notification.success({ message: '已清除过期期限，Key 恢复不限期调用' })
      return true
    }
    catch (cause) {
      if (cause instanceof PluginApiError && cause.status === 409) {
        notification.warning({ message: cause.message })
        await refresh()
        return false
      }
      const message = cause instanceof Error
        ? cause.message
        : '清除过期期限失败'
      notification.error({ message })
      return false
    }
    finally {
      saving.value = false
    }
  }

  onMounted(() => {
    void refresh()
    tickTimer = window.setInterval(() => {
      serverNowMs.value += 30_000
    }, 30_000)
  })

  onBeforeUnmount(() => {
    if (tickTimer !== undefined)
      window.clearInterval(tickTimer)
  })

  return {
    items: liveItems,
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
  }
}
