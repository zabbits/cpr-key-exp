<script setup lang="ts">
import type { KeyExpirationItem, SetExpirationInput } from '@/api/types'
import { ZButton, ZDialog, ZFormItem, ZInput } from '@codex-proxy/ui'
import { computed, shallowRef, useId, watch } from 'vue'
import { formatLocalDateTime, parseDatetimeLocalValue, toDatetimeLocalValue } from '@/utils/format'

const props = defineProps<{
  item: KeyExpirationItem | null
  nowMs: number
  saving: boolean
}>()

const emit = defineEmits<{
  save: [input: SetExpirationInput]
}>()

const open = defineModel<boolean>({ default: false })

const datetimeInputId = useId()
const datetimeValue = shallowRef('')
const noteValue = shallowRef('')
const validationError = shallowRef<string | null>(null)

const presets: ReadonlyArray<{ label: string, offsetMs: number }> = [
  { label: '+1 小时', offsetMs: 3_600_000 },
  { label: '+24 小时', offsetMs: 86_400_000 },
  { label: '+7 天', offsetMs: 7 * 86_400_000 },
  { label: '+30 天', offsetMs: 30 * 86_400_000 },
  { label: '+90 天', offsetMs: 90 * 86_400_000 },
  { label: '+1 年', offsetMs: 365 * 86_400_000 },
]

const parsedMs = computed(() => parseDatetimeLocalValue(datetimeValue.value))
const previewIso = computed(() => {
  if (parsedMs.value === null)
    return null
  return new Date(parsedMs.value).toISOString().replace('.000Z', 'Z')
})
const isPastSelection = computed(() => parsedMs.value !== null && parsedMs.value <= props.nowMs)

function initializeForm() {
  validationError.value = null
  const current = props.item
  if (!current)
    return
  const initialMs = current.expiresAtMs ?? (props.nowMs + 7 * 86_400_000)
  datetimeValue.value = toDatetimeLocalValue(initialMs)
  noteValue.value = current.note ?? ''
}

watch([
  open,
  () => props.item,
], ([isOpen]) => {
  if (isOpen)
    initializeForm()
})

function applyPreset(offsetMs: number) {
  validationError.value = null
  const baseMs = Math.max(props.nowMs, Date.now())
  datetimeValue.value = toDatetimeLocalValue(baseMs + offsetMs)
}

function submit() {
  if (!props.item || props.saving)
    return
  const expiresAtMs = parsedMs.value
  if (expiresAtMs === null) {
    validationError.value = '请选择有效的过期日期与时间'
    return
  }
  const trimmedNote = noteValue.value.trim()
  if (Array.from(trimmedNote).length > 200) {
    validationError.value = '备注不能超过 200 个字符'
    return
  }
  validationError.value = null
  emit('save', {
    clientKeyId: props.item.id,
    expiresAtMs,
    note: trimmedNote || null,
    expectedVersion: props.item.version,
  })
}
</script>

<template>
  <ZDialog
    v-model="open"
    destroy-on-close
    :title="item?.expiresAtMs ? '修改过期期限' : '设置过期期限'"
    :description="item ? `${item.name}（${item.id}）` : undefined"
    width="30rem"
    :show-close="!saving"
    :close-on-click-modal="!saving"
    :close-on-press-escape="!saving"
  >
    <div class="flex flex-col gap-4">
      <div class="flex flex-col gap-2">
        <span class="text-z-xs font-medium text-z-text-secondary">快捷期限（从当前时间起算）</span>
        <div class="flex flex-wrap gap-1.5">
          <ZButton
            v-for="preset in presets"
            :key="preset.label"
            size="small"
            :disabled="saving"
            @click="applyPreset(preset.offsetMs)"
          >
            {{ preset.label }}
          </ZButton>
        </div>
      </div>

      <ZFormItem label="到期时间">
        <input
          :id="datetimeInputId"
          v-model="datetimeValue"
          type="datetime-local"
          aria-label="到期时间"
          :disabled="saving"
          class="h-9 w-full rounded-z bg-z-input-bg px-3 text-z-sm text-z-text outline-none transition-shadow hover:shadow-z-input-hover focus:shadow-z-input-active disabled:opacity-60"
        >
        <p v-if="parsedMs !== null" class="mt-1.5 mb-0 font-mono text-z-xs text-z-text-secondary">
          本地 {{ formatLocalDateTime(parsedMs) }} · UTC {{ previewIso }}
        </p>
        <p
          v-if="isPastSelection"
          class="mt-1 mb-0 text-z-xs text-z-warning-text"
        >
          所选时间早于当前时刻，保存后将立即拦截该 Key 的调用
        </p>
      </ZFormItem>

      <ZFormItem label="备注（可选）">
        <ZInput
          v-model="noteValue"
          placeholder="例如 7 天试用、外部合作方"
          :disabled="saving"
          maxlength="200"
        />
      </ZFormItem>

      <p v-if="validationError" class="m-0 text-z-xs text-z-error-text" role="alert">
        {{ validationError }}
      </p>
    </div>

    <template #footer>
      <div class="flex items-center justify-end gap-2">
        <ZButton :disabled="saving" @click="open = false">
          取消
        </ZButton>
        <ZButton type="primary" :loading="saving" @click="submit">
          保存
        </ZButton>
      </div>
    </template>
  </ZDialog>
</template>
