export const MAX_TIMESTAMP_MS = 253_402_207_200_999

const MINUTE_MS = 60_000
const HOUR_MS = 3_600_000
const DAY_MS = 86_400_000

export interface LocalDateTimeParts {
  year: number
  month: number
  day: number
  hour: number
  minute: number
}

function pad2(value: number): string {
  return String(value).padStart(2, '0')
}

export function formatDateTime(timestampMs: number): string {
  const date = new Date(timestampMs)
  const year = date.getFullYear()
  const month = pad2(date.getMonth() + 1)
  const day = pad2(date.getDate())
  const hour = pad2(date.getHours())
  const minute = pad2(date.getMinutes())
  const second = date.getSeconds()
  const base = `${year}/${month}/${day} ${hour}:${minute}`
  return second === 0
    ? base
    : `${base}:${pad2(second)}`
}

export function formatLocalParts(parts: LocalDateTimeParts): string {
  return `${parts.year}/${pad2(parts.month)}/${pad2(parts.day)} ${pad2(parts.hour)}:${pad2(parts.minute)}`
}

export function toLocalDateTimeParts(timestampMs: number): LocalDateTimeParts {
  const date = new Date(timestampMs)
  return {
    year: date.getFullYear(),
    month: date.getMonth() + 1,
    day: date.getDate(),
    hour: date.getHours(),
    minute: date.getMinutes(),
  }
}

export function addDaysEndOfDay(baseNowMs: number, days: number): LocalDateTimeParts {
  const base = new Date(baseNowMs)
  const target = new Date(base.getFullYear(), base.getMonth(), base.getDate() + days, 23, 59, 0, 0)
  return {
    year: target.getFullYear(),
    month: target.getMonth() + 1,
    day: target.getDate(),
    hour: 23,
    minute: 59,
  }
}

export function addYearsEndOfDay(baseNowMs: number, years: number): LocalDateTimeParts {
  const base = new Date(baseNowMs)
  const targetYear = Math.min(9999, base.getFullYear() + years)
  const targetMonth = base.getMonth() + 1
  const maxDay = new Date(targetYear, targetMonth, 0).getDate()
  const clampedDay = targetYear === 9999 && targetMonth === 12
    ? Math.min(base.getDate(), 30)
    : Math.min(base.getDate(), maxDay)
  return {
    year: targetYear,
    month: targetMonth,
    day: clampedDay,
    hour: 23,
    minute: 59,
  }
}

export function sameLocalParts(a: LocalDateTimeParts, b: LocalDateTimeParts): boolean {
  return a.year === b.year
    && a.month === b.month
    && a.day === b.day
    && a.hour === b.hour
    && a.minute === b.minute
}

export function resolveLocalDateTime(
  parts: LocalDateTimeParts,
): { ok: true, timestampMs: number } | { ok: false, message: string } {
  if (parts.year < 1970 || parts.year > 9999)
    return { ok: false, message: '到期时间必须在 1970 至 9999 年之间' }

  const date = new Date(parts.year, parts.month - 1, parts.day, parts.hour, parts.minute, 0, 0)
  const timestampMs = date.getTime()
  if (
    !Number.isFinite(timestampMs)
    || date.getFullYear() !== parts.year
    || date.getMonth() + 1 !== parts.month
    || date.getDate() !== parts.day
    || date.getHours() !== parts.hour
    || date.getMinutes() !== parts.minute
  ) {
    return { ok: false, message: '所选本地时间无效（如夏令时不存在时刻）' }
  }

  if (timestampMs < 1 || timestampMs > MAX_TIMESTAMP_MS)
    return { ok: false, message: '到期时间必须在 1970 至 9999 年之间' }

  return {
    ok: true,
    timestampMs: Math.trunc(timestampMs),
  }
}

export function formatRelativeDeadline(expiresAtMs: number, nowMs: number): string {
  const diff = expiresAtMs - nowMs
  const expired = diff <= 0
  const abs = Math.abs(diff)

  if (abs < MINUTE_MS)
    return expired ? '刚刚过期' : '不足 1 分钟'

  if (abs < HOUR_MS) {
    const minutes = Math.max(1, Math.floor(abs / MINUTE_MS))
    return expired
      ? `已过期 ${minutes} 分钟`
      : `剩余 ${minutes} 分钟`
  }

  if (abs < DAY_MS) {
    const hours = Math.floor(abs / HOUR_MS)
    const minutes = Math.floor((abs % HOUR_MS) / MINUTE_MS)
    const text = minutes > 0
      ? `${hours} 小时 ${minutes} 分钟`
      : `${hours} 小时`
    return expired
      ? `已过期 ${text}`
      : `剩余 ${text}`
  }

  const days = Math.floor(abs / DAY_MS)
  if (days >= 365) {
    const years = Math.floor(days / 365)
    const remDays = days % 365
    const text = remDays > 0
      ? `${years} 年 ${remDays} 天`
      : `${years} 年`
    return expired
      ? `已过期 ${text}`
      : `剩余 ${text}`
  }

  const hours = Math.floor((abs % DAY_MS) / HOUR_MS)
  const text = days < 7 && hours > 0
    ? `${days} 天 ${hours} 小时`
    : `${days} 天`
  return expired
    ? `已过期 ${text}`
    : `剩余 ${text}`
}
