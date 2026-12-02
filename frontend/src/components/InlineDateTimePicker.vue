<script setup lang="ts">
import type { LocalDateTimeParts } from '@/format'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import { computed, ref, shallowRef, watch } from 'vue'
import { addDaysEndOfDay, addYearsEndOfDay, sameLocalParts, toLocalDateTimeParts } from '@/format'

const props = defineProps<{
  modelValue: LocalDateTimeParts
  nowMs: number
  disabled?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: LocalDateTimeParts]
  'submit': []
}>()

const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日']
const MONTHS = Array.from({ length: 12 }, (_, index) => index + 1)

type PanelMode = 'day' | 'month' | 'year'

const panelMode = shallowRef<PanelMode>('day')
const viewYear = shallowRef(props.modelValue.year)
const viewMonth = shallowRef(props.modelValue.month)

const hourText = ref(pad2(props.modelValue.hour))
const minuteText = ref(pad2(props.modelValue.minute))

watch(
  () => props.modelValue,
  (next) => {
    hourText.value = pad2(next.hour)
    minuteText.value = pad2(next.minute)
  },
)

const todayParts = computed(() => toLocalDateTimeParts(props.nowMs))

const decadeStart = computed(() => Math.floor(viewYear.value / 12) * 12)
const yearGrid = computed(() =>
  Array.from({ length: 12 }, (_, index) => decadeStart.value + index),
)

const presets = computed(() => [
  {
    label: '7 天',
    parts: addDaysEndOfDay(props.nowMs, 7),
  },
  {
    label: '30 天',
    parts: addDaysEndOfDay(props.nowMs, 30),
  },
  {
    label: '90 天',
    parts: addDaysEndOfDay(props.nowMs, 90),
  },
  {
    label: '1 年',
    parts: addYearsEndOfDay(props.nowMs, 1),
  },
])

interface DayCell {
  key: string
  year: number
  month: number
  day: number
  inCurrentMonth: boolean
  isToday: boolean
  isSelected: boolean
  disabled: boolean
}

const dayCells = computed<DayCell[]>(() => {
  const year = viewYear.value
  const month = viewMonth.value
  const firstWeekday = (new Date(year, month - 1, 1).getDay() + 6) % 7
  const today = todayParts.value
  const selected = props.modelValue

  return Array.from({ length: 42 }, (_, index) => {
    const date = new Date(year, month - 1, 1 - firstWeekday + index)
    const cellYear = date.getFullYear()
    const cellMonth = date.getMonth() + 1
    const cellDay = date.getDate()
    return {
      key: `${cellYear}-${cellMonth}-${cellDay}`,
      year: cellYear,
      month: cellMonth,
      day: cellDay,
      inCurrentMonth: cellYear === year && cellMonth === month,
      isToday: cellYear === today.year && cellMonth === today.month && cellDay === today.day,
      isSelected: cellYear === selected.year && cellMonth === selected.month && cellDay === selected.day,
      disabled: isDateDisabled(cellYear, cellMonth, cellDay),
    }
  })
})

const showTodayJump = computed(() =>
  panelMode.value !== 'day'
  || viewYear.value !== todayParts.value.year
  || viewMonth.value !== todayParts.value.month,
)

const isEndOfDay = computed(() =>
  props.modelValue.hour === 23 && props.modelValue.minute === 59,
)

function pad2(value: number): string {
  return String(value).padStart(2, '0')
}

function isDateDisabled(year: number, month: number, day: number): boolean {
  if (year < 1970 || year > 9999)
    return true
  return year === 9999 && month === 12 && day >= 31
}

function updateParts(next: LocalDateTimeParts) {
  if (props.disabled)
    return
  emit('update:modelValue', next)
}

function applyPreset(parts: LocalDateTimeParts) {
  if (props.disabled)
    return
  viewYear.value = parts.year
  viewMonth.value = parts.month
  panelMode.value = 'day'
  updateParts(parts)
}

function pickDay(cell: DayCell) {
  if (props.disabled || cell.disabled)
    return
  viewYear.value = cell.year
  viewMonth.value = cell.month
  updateParts({
    ...props.modelValue,
    year: cell.year,
    month: cell.month,
    day: cell.day,
  })
}

function pickMonth(month: number) {
  if (props.disabled)
    return
  viewMonth.value = month
  panelMode.value = 'day'
}

function pickYear(year: number) {
  if (props.disabled || year < 1970 || year > 9999)
    return
  viewYear.value = year
  panelMode.value = 'month'
}

function stepPrev() {
  if (props.disabled)
    return
  if (panelMode.value === 'day') {
    if (viewYear.value === 1970 && viewMonth.value === 1)
      return
    if (viewMonth.value === 1) {
      viewYear.value -= 1
      viewMonth.value = 12
    }
    else {
      viewMonth.value -= 1
    }
  }
  else if (panelMode.value === 'month') {
    viewYear.value = Math.max(1970, viewYear.value - 1)
  }
  else {
    viewYear.value = Math.max(1970, viewYear.value - 12)
  }
}

function stepNext() {
  if (props.disabled)
    return
  if (panelMode.value === 'day') {
    if (viewYear.value === 9999 && viewMonth.value === 12)
      return
    if (viewMonth.value === 12) {
      viewYear.value += 1
      viewMonth.value = 1
    }
    else {
      viewMonth.value += 1
    }
  }
  else if (panelMode.value === 'month') {
    viewYear.value = Math.min(9999, viewYear.value + 1)
  }
  else {
    viewYear.value = Math.min(9999, viewYear.value + 12)
  }
}

function toggleHeaderMode() {
  if (props.disabled)
    return
  if (panelMode.value === 'day')
    panelMode.value = 'month'
  else if (panelMode.value === 'month')
    panelMode.value = 'year'
  else
    panelMode.value = 'day'
}

function jumpToday() {
  if (props.disabled)
    return
  const today = todayParts.value
  viewYear.value = today.year
  viewMonth.value = today.month
  panelMode.value = 'day'
  updateParts({
    ...props.modelValue,
    year: today.year,
    month: today.month,
    day: today.day,
  })
}

function commitHour(raw: string) {
  const digits = raw.replace(/\D/g, '')
  if (!digits) {
    hourText.value = pad2(props.modelValue.hour)
    return
  }
  const clamped = Math.min(23, Math.max(0, Number(digits)))
  hourText.value = pad2(clamped)
  if (clamped !== props.modelValue.hour) {
    updateParts({ ...props.modelValue, hour: clamped })
  }
}

function commitMinute(raw: string) {
  const digits = raw.replace(/\D/g, '')
  if (!digits) {
    minuteText.value = pad2(props.modelValue.minute)
    return
  }
  const clamped = Math.min(59, Math.max(0, Number(digits)))
  minuteText.value = pad2(clamped)
  if (clamped !== props.modelValue.minute) {
    updateParts({ ...props.modelValue, minute: clamped })
  }
}

function handleHourInput(event: Event) {
  const value = (event.target as HTMLInputElement).value.replace(/\D/g, '').slice(0, 2)
  hourText.value = value
  if (value.length === 2) {
    const num = Math.min(23, Number(value))
    hourText.value = pad2(num)
    if (num !== props.modelValue.hour)
      updateParts({ ...props.modelValue, hour: num })
  }
}

function handleMinuteInput(event: Event) {
  const value = (event.target as HTMLInputElement).value.replace(/\D/g, '').slice(0, 2)
  minuteText.value = value
  if (value.length === 2) {
    const num = Math.min(59, Number(value))
    minuteText.value = pad2(num)
    if (num !== props.modelValue.minute)
      updateParts({ ...props.modelValue, minute: num })
  }
}

function stepHour(delta: number) {
  if (props.disabled)
    return
  const next = (props.modelValue.hour + delta + 24) % 24
  hourText.value = pad2(next)
  updateParts({ ...props.modelValue, hour: next })
}

function stepMinute(delta: number) {
  if (props.disabled)
    return
  const next = (props.modelValue.minute + delta + 60) % 60
  minuteText.value = pad2(next)
  updateParts({ ...props.modelValue, minute: next })
}

function selectAll(event: FocusEvent) {
  const input = event.target as HTMLInputElement | null
  input?.select()
}

function handleHourKeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowUp') {
    event.preventDefault()
    stepHour(1)
  }
  else if (event.key === 'ArrowDown') {
    event.preventDefault()
    stepHour(-1)
  }
  else if (event.key === 'Enter') {
    event.preventDefault()
    commitHour(hourText.value)
    emit('submit')
  }
}

function handleMinuteKeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowUp') {
    event.preventDefault()
    stepMinute(1)
  }
  else if (event.key === 'ArrowDown') {
    event.preventDefault()
    stepMinute(-1)
  }
  else if (event.key === 'Enter') {
    event.preventDefault()
    commitMinute(minuteText.value)
    emit('submit')
  }
}

function setTime(hour: number, minute: number) {
  if (props.disabled)
    return
  hourText.value = pad2(hour)
  minuteText.value = pad2(minute)
  updateParts({ ...props.modelValue, hour, minute })
}

function setCurrentTime() {
  const now = toLocalDateTimeParts(props.nowMs)
  setTime(now.hour, now.minute)
}
</script>

<template>
  <div class="flex flex-col gap-3 rounded-z-lg bg-z-fill-alter p-3">
    <div class="grid grid-cols-4 gap-1.5" role="group" aria-label="快捷期限">
      <button
        v-for="preset in presets"
        :key="preset.label"
        type="button"
        :disabled="disabled"
        class="h-7 cursor-pointer rounded-z-sm border-0 text-z-xs font-medium transition-[background-color,color,transform] duration-150 motion-safe:active:scale-[0.97] motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-50"
        :class="sameLocalParts(modelValue, preset.parts)
          ? 'bg-z-primary text-z-text-light-solid'
          : 'bg-z-bg-container text-z-text-secondary hover:bg-z-fill-tertiary hover:text-z-text'"
        @click="applyPreset(preset.parts)"
      >
        {{ preset.label }}
      </button>
    </div>

    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between gap-1">
        <button
          type="button"
          :disabled="disabled"
          aria-label="上一周期"
          class="inline-flex size-7 cursor-pointer items-center justify-center rounded-z-sm border-0 bg-transparent text-z-text-secondary transition-colors hover:bg-z-fill-tertiary hover:text-z-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-40"
          @click="stepPrev"
        >
          <ChevronLeft class="size-4" aria-hidden="true" />
        </button>

        <div class="flex items-center gap-1.5">
          <button
            type="button"
            :disabled="disabled"
            class="cursor-pointer rounded-z-sm border-0 bg-transparent px-2 py-1 text-z-sm font-heavy tracking-[-0.01em] text-z-text tabular-nums transition-colors hover:bg-z-fill-tertiary hover:text-z-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-50"
            @click="toggleHeaderMode"
          >
            <template v-if="panelMode === 'day'">
              {{ viewYear }} 年 {{ viewMonth }} 月
            </template>
            <template v-else-if="panelMode === 'month'">
              {{ viewYear }} 年
            </template>
            <template v-else>
              {{ decadeStart }} – {{ decadeStart + 11 }}
            </template>
          </button>

          <button
            v-if="showTodayJump"
            type="button"
            :disabled="disabled"
            class="cursor-pointer rounded-z-sm border-0 bg-z-bg-container px-1.5 py-0.5 text-[11px] font-medium text-z-text-secondary transition-colors hover:text-z-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-50"
            @click="jumpToday"
          >
            今天
          </button>
        </div>

        <button
          type="button"
          :disabled="disabled"
          aria-label="下一周期"
          class="inline-flex size-7 cursor-pointer items-center justify-center rounded-z-sm border-0 bg-transparent text-z-text-secondary transition-colors hover:bg-z-fill-tertiary hover:text-z-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-40"
          @click="stepNext"
        >
          <ChevronRight class="size-4" aria-hidden="true" />
        </button>
      </div>

      <template v-if="panelMode === 'day'">
        <div class="grid grid-cols-7 gap-0.5 text-center">
          <span
            v-for="weekday in WEEKDAYS"
            :key="weekday"
            class="py-1 text-[11px] font-medium text-z-text-tertiary"
          >
            {{ weekday }}
          </span>
        </div>

        <div class="grid grid-cols-7 gap-0.5">
          <button
            v-for="cell in dayCells"
            :key="cell.key"
            type="button"
            :disabled="disabled || cell.disabled"
            :aria-pressed="cell.isSelected"
            class="h-7.5 cursor-pointer rounded-z-sm border-0 text-z-xs tabular-nums transition-[background-color,color,transform] duration-150 motion-safe:active:scale-[0.94] motion-reduce:transition-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-30"
            :class="[
              cell.isSelected
                ? 'bg-z-primary font-semibold text-z-text-light-solid'
                : cell.isToday
                  ? 'bg-z-primary-container font-semibold text-z-primary-on-container hover:bg-z-primary-container-hover'
                  : cell.inCurrentMonth
                    ? 'bg-transparent text-z-text hover:bg-z-fill-tertiary'
                    : 'bg-transparent text-z-text-quaternary hover:bg-z-fill-tertiary hover:text-z-text-secondary',
            ]"
            @click="pickDay(cell)"
          >
            {{ cell.day }}
          </button>
        </div>
      </template>

      <div v-else-if="panelMode === 'month'" class="grid grid-cols-4 gap-1.5 py-2">
        <button
          v-for="month in MONTHS"
          :key="month"
          type="button"
          :disabled="disabled"
          class="h-9 cursor-pointer rounded-z-sm border-0 text-z-xs font-medium tabular-nums transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-50"
          :class="viewYear === modelValue.year && month === modelValue.month
            ? 'bg-z-primary font-semibold text-z-text-light-solid'
            : 'bg-z-bg-container text-z-text hover:bg-z-fill-tertiary'"
          @click="pickMonth(month)"
        >
          {{ month }} 月
        </button>
      </div>

      <div v-else class="grid grid-cols-4 gap-1.5 py-2">
        <button
          v-for="year in yearGrid"
          :key="year"
          type="button"
          :disabled="disabled || year < 1970 || year > 9999"
          class="h-9 cursor-pointer rounded-z-sm border-0 text-z-xs font-medium tabular-nums transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-30"
          :class="year === modelValue.year
            ? 'bg-z-primary font-semibold text-z-text-light-solid'
            : 'bg-z-bg-container text-z-text hover:bg-z-fill-tertiary'"
          @click="pickYear(year)"
        >
          {{ year }}
        </button>
      </div>
    </div>

    <div class="flex items-center justify-between gap-2 border-t border-z-border-secondary/70 pt-2.5">
      <div class="flex items-center gap-1.5">
        <span class="text-z-xs text-z-text-secondary">时间</span>
        <div class="inline-flex items-center gap-0.5 rounded-z-sm bg-z-bg-container px-1.5 py-0.5 shadow-z-input">
          <input
            :value="hourText"
            type="text"
            inputmode="numeric"
            maxlength="2"
            aria-label="小时"
            :disabled="disabled"
            class="w-6 border-0 bg-transparent text-center font-mono text-z-xs font-semibold text-z-text tabular-nums outline-none disabled:opacity-50"
            @focus="selectAll"
            @input="handleHourInput"
            @blur="commitHour(hourText)"
            @keydown="handleHourKeydown"
          >
          <span class="font-mono text-z-xs text-z-text-tertiary" aria-hidden="true">:</span>
          <input
            :value="minuteText"
            type="text"
            inputmode="numeric"
            maxlength="2"
            aria-label="分钟"
            :disabled="disabled"
            class="w-6 border-0 bg-transparent text-center font-mono text-z-xs font-semibold text-z-text tabular-nums outline-none disabled:opacity-50"
            @focus="selectAll"
            @input="handleMinuteInput"
            @blur="commitMinute(minuteText)"
            @keydown="handleMinuteKeydown"
          >
        </div>
      </div>

      <div class="flex items-center gap-1">
        <button
          type="button"
          :disabled="disabled"
          class="h-6.5 cursor-pointer rounded-z-sm border-0 bg-z-bg-container px-2 text-[11px] font-medium text-z-text-secondary transition-colors hover:bg-z-fill-tertiary hover:text-z-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-50"
          @click="setCurrentTime"
        >
          此刻
        </button>
        <button
          type="button"
          :disabled="disabled"
          class="h-6.5 cursor-pointer rounded-z-sm border-0 px-2 font-mono text-[11px] font-medium tabular-nums transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-z-control-outline disabled:cursor-not-allowed disabled:opacity-50"
          :class="isEndOfDay
            ? 'bg-z-primary-container text-z-primary-on-container'
            : 'bg-z-bg-container text-z-text-secondary hover:bg-z-fill-tertiary hover:text-z-text'"
          @click="setTime(23, 59)"
        >
          23:59
        </button>
      </div>
    </div>
  </div>
</template>
