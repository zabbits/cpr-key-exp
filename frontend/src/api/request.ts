import { isRecord } from '@/utils/guards'
import { getHost } from './host'

export interface RequestOptions {
  method: 'GET' | 'POST'
  url: string
  query?: Record<string, string | number | undefined>
  data?: unknown
}

export class PluginApiError extends Error {
  readonly status: number
  readonly code: string

  constructor(status: number, code: string, message: string) {
    super(message)
    this.name = 'PluginApiError'
    this.status = status
    this.code = code
  }
}

function buildQuery(query?: Record<string, string | number | undefined>): string | undefined {
  if (!query)
    return undefined
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== '')
      params.set(key, String(value))
  }
  const encoded = params.toString()
  return encoded || undefined
}

export default async function request<T>({ url, method, query, data }: RequestOptions): Promise<T> {
  if (!url || url.startsWith('/'))
    throw new Error('插件管理路径必须是非空相对路径')

  const reply = await getHost().request({
    path: url,
    method,
    query: buildQuery(query),
    ...(data === undefined
      ? {}
      : {
          contentType: 'application/json',
          body: JSON.stringify(data),
        }),
  })
  if (reply.contentType.split(';', 1)[0]?.trim().toLowerCase() !== 'application/json')
    throw new Error('插件返回了不支持的内容类型')

  let value: unknown
  try {
    value = JSON.parse(new TextDecoder().decode(reply.body))
  }
  catch (error) {
    throw new Error('插件返回了无效 JSON', { cause: error })
  }

  if (reply.status < 200 || reply.status >= 300) {
    const errorObject = isRecord(value) && isRecord(value.error)
      ? value.error
      : null
    const code = errorObject && typeof errorObject.code === 'string'
      ? errorObject.code
      : 'request_failed'
    const message = errorObject && typeof errorObject.message === 'string'
      ? errorObject.message
      : `插件请求失败（HTTP ${reply.status}）`
    throw new PluginApiError(reply.status, code, message)
  }

  return value as T
}
