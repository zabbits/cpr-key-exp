const localFormatter = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hour12: false,
})

const DATETIME_LOCAL_PATTERN = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/
const MAX_TIMESTAMP_MS = 253_402_207_200_999

function pad2(value: number): string {
  return String(value).padStart(2, '0')
}

export function formatLocalDateTime(timestampMs: number): string {
  return localFormatter.format(new Date(timestampMs))
}

export function toDatetimeLocalValue(timestampMs: number): string {
  const date = new Date(timestampMs)
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}T${pad2(date.getHours())}:${pad2(date.getMinutes())}`
}

export function parseDatetimeLocal(value: string): { ok: true, timestampMs: number } | { ok: false, message: string } {
  const match = DATETIME_LOCAL_PATTERN.exec(value.trim())
  if (!match)
    return { ok: false, message: '请选择有效的过期日期与时间' }

  const year = Number(match[1])
  const month = Number(match[2])
  const day = Number(match[3])
  const hour = Number(match[4])
  const minute = Number(match[5])
  const second = match[6]
    ? Number(match[6])
    : 0

  if (year < 1970 || year > 9999)
    return { ok: false, message: '过期时间必须在 1970 至 9999 年之间' }

  const date = new Date(year, month - 1, day, hour, minute, second, 0)
  const timestampMs = date.getTime()
  if (
    !Number.isFinite(timestampMs)
    || date.getFullYear() !== year
    || date.getMonth() + 1 !== month
    || date.getDate() !== day
    || date.getHours() !== hour
    || date.getMinutes() !== minute
    || date.getSeconds() !== second
  ) {
    return { ok: false, message: '所选本地时间无效（如夏令时不存在时刻）' }
  }

  if (timestampMs < 1 || timestampMs > MAX_TIMESTAMP_MS)
    return { ok: false, message: '过期时间必须在 1970 至 9999 年之间' }

  return {
    ok: true,
    timestampMs: Math.trunc(timestampMs),
  }
}
