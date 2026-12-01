// @env browser
export interface PluginHost {
  readonly version: 2
  readonly theme: 'light' | 'dark'
  request: (input: {
    method: 'GET' | 'POST'
    path: string
    query?: string
    contentType?: string
    body?: string
  }) => Promise<{
    status: number
    contentType: string
    body: ArrayBuffer
  }>
}

export interface KeyExpirationItem {
  keyRef: string
  maskedId: string
  name: string
  enabled: boolean
  expiresAtMs: number | null
  version: number | null
}

export interface KeyListResponse {
  serverNowMs: number
  items: KeyExpirationItem[]
  nextCursor: string | null
}

export interface SetExpirationResponse {
  keyRef: string
  expiresAtMs: number
  version: number
  serverNowMs: number
}

export interface ClearExpirationResponse {
  keyRef: string
  deleted: boolean
  serverNowMs: number
}

export class PluginApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.name = 'PluginApiError'
    this.status = status
  }
}

async function request<T>(
  method: 'GET' | 'POST',
  path: string,
  options?: { query?: Record<string, string | number | undefined>, data?: unknown },
): Promise<T> {
  const host = window.codexProxyPlugin
  if (!host || host.version !== 2)
    throw new Error('请从网关的插件管理页面打开')

  let query: string | undefined
  if (options?.query) {
    const params = new URLSearchParams()
    for (const [k, v] of Object.entries(options.query)) {
      if (v !== undefined && v !== '')
        params.set(k, String(v))
    }
    query = params.toString() || undefined
  }

  const reply = await host.request({
    method,
    path,
    query,
    ...(options?.data === undefined
      ? {}
      : {
          contentType: 'application/json',
          body: JSON.stringify(options.data),
        }),
  })

  if (reply.contentType.split(';', 1)[0]?.trim().toLowerCase() !== 'application/json')
    throw new Error('插件返回了不支持的内容类型')

  let value: unknown
  try {
    value = JSON.parse(new TextDecoder().decode(reply.body))
  }
  catch (cause) {
    throw new Error('插件返回了无效 JSON', { cause })
  }

  if (reply.status < 200 || reply.status >= 300) {
    const err = value && typeof value === 'object' && 'error' in value
      ? (value as { error?: { message?: unknown } }).error
      : undefined
    const message = typeof err?.message === 'string'
      ? err.message
      : `插件请求失败（HTTP ${reply.status}）`
    throw new PluginApiError(reply.status, message)
  }

  return value as T
}

export function listKeys(params?: { cursor?: string, limit?: number }): Promise<KeyListResponse> {
  return request<KeyListResponse>('GET', 'api/keys', { query: params })
}

export function setExpiration(input: {
  keyRef: string
  expiresAtMs: number
  expectedVersion?: number | null
}): Promise<SetExpirationResponse> {
  return request<SetExpirationResponse>('POST', 'api/expiration/set', { data: input })
}

export function clearExpiration(input: {
  keyRef: string
  expectedVersion: number
}): Promise<ClearExpirationResponse> {
  return request<ClearExpirationResponse>('POST', 'api/expiration/clear', { data: input })
}
