<script setup lang="ts">
import type { KeyExpirationItem } from '@/api/types'
import { ZButton, ZEmpty } from '@codex-proxy/ui'
import { Clock, RotateCcw } from '@lucide/vue'
import { formatLocalDateTime, formatRelativeDeadline } from '@/utils/format'

defineProps<{
  items: KeyExpirationItem[]
  nowMs: number
  loading: boolean
  saving: boolean
  hasFilter: boolean
}>()

const emit = defineEmits<{
  edit: [item: KeyExpirationItem]
  clear: [item: KeyExpirationItem]
}>()

function statusText(item: KeyExpirationItem): string {
  if (item.status === 'active')
    return '生效中'
  if (item.status === 'expired')
    return '已过期'
  return '不限期'
}

function statusClass(item: KeyExpirationItem): string {
  if (item.status === 'active')
    return 'bg-z-success-container text-z-success-on-container'
  if (item.status === 'expired')
    return 'bg-z-error-container text-z-error-on-container'
  return 'bg-z-fill-secondary text-z-text-secondary'
}
</script>

<template>
  <div v-if="!loading && items.length === 0" class="py-10">
    <ZEmpty :description="hasFilter ? '没有符合筛选条件的 Client Key' : '当前网关还没有 Client Key'" />
  </div>

  <div v-else class="overflow-x-auto">
    <table class="w-full min-w-[680px] border-collapse text-left text-z-sm">
      <thead>
        <tr class="border-b border-z-border-secondary text-z-xs font-medium text-z-text-secondary">
          <th scope="col" class="px-4 py-2.5">
            Client Key
          </th>
          <th scope="col" class="px-4 py-2.5">
            期限状态
          </th>
          <th scope="col" class="px-4 py-2.5">
            过期时间
          </th>
          <th scope="col" class="px-4 py-2.5">
            备注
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
              :class="statusClass(item)"
            >
              {{ statusText(item) }}
            </span>
          </td>

          <td class="px-4 py-3 align-middle">
            <div v-if="item.expiresAtMs !== null" class="flex flex-col gap-0.5">
              <span class="font-mono text-z-sm text-z-text">
                {{ formatLocalDateTime(item.expiresAtMs) }}
              </span>
              <span
                class="text-z-xs"
                :class="item.status === 'expired' ? 'text-z-error-text' : 'text-z-text-secondary'"
                :title="item.expiresAtIso ?? undefined"
              >
                {{ formatRelativeDeadline(item.expiresAtMs, nowMs) }}
              </span>
            </div>
            <span v-else class="text-z-text-tertiary">—</span>
          </td>

          <td class="max-w-[220px] truncate px-4 py-3 align-middle text-z-text-secondary" :title="item.note ?? undefined">
            {{ item.note || '—' }}
          </td>

          <td class="px-4 py-3 text-right align-middle">
            <div class="inline-flex items-center justify-end gap-1.5">
              <ZButton
                size="small"
                :disabled="saving"
                @click="emit('edit', item)"
              >
                <Clock class="size-3.5" aria-hidden="true" />
                {{ item.expiresAtMs !== null ? '修改' : '设置期限' }}
              </ZButton>
              <ZButton
                v-if="item.expiresAtMs !== null"
                variant="text"
                size="small"
                :disabled="saving"
                @click="emit('clear', item)"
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
</template>
