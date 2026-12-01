const localFormatter = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hour12: false,
})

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

export function parseDatetimeLocalValue(value: string): number | null {
  const trimmed = value.trim()
  if (!trimmed)
    return null
  const timestamp = new Date(trimmed).getTime()
  if (!Number.isFinite(timestamp) || timestamp < 1)
    return null
  return Math.trunc(timestamp)
}

export function formatRelativeDeadline(expiresAtMs: number, nowMs: number): string {
  const diffMs = expiresAtMs - nowMs
  const expired = diffMs <= 0
  const absSeconds = Math.max(1, Math.floor(Math.abs(diffMs) / 1000))
  const days = Math.floor(absSeconds / 86_400)
  const hours = Math.floor((absSeconds % 86_400) / 3_600)
  const minutes = Math.floor((absSeconds % 3_600) / 60)

  let span: string
  if (days > 0) {
    span = hours > 0
      ? `${days} 天 ${hours} 小时`
      : `${days} 天`
  }
  else if (hours > 0) {
    span = minutes > 0
      ? `${hours} 小时 ${minutes} 分钟`
      : `${hours} 小时`
  }
  else if (minutes > 0) {
    span = `${minutes} 分钟`
  }
  else {
    span = `${absSeconds} 秒`
  }

  return expired
    ? `已过期 ${span}`
    : `剩余 ${span}`
}
