export const MAX_TIMESTAMP_MS = 253_402_207_200_999

const MINUTE_MS = 60_000
const HOUR_MS = 3_600_000
const DAY_MS = 86_400_000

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

export function validateExpirationDate(
  date: Date | null,
): { ok: true, timestampMs: number } | { ok: false, message: string } {
  if (!(date instanceof Date) || !Number.isFinite(date.getTime()))
    return { ok: false, message: '请选择有效的到期日期与时间' }

  const timestampMs = Math.trunc(date.getTime())
  if (timestampMs < 1 || timestampMs > MAX_TIMESTAMP_MS)
    return { ok: false, message: '到期时间必须在 1970 至 9999 年之间' }

  return { ok: true, timestampMs }
}
