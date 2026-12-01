// @env browser
import type { KeyExpirationItem, PluginHost, PluginManagementRequest } from '@/api/types'
import { applyTheme, createTheme } from '@codex-proxy/ui/theme'

const encoder = new TextEncoder()

interface MockRecord {
  expiresAtMs: number
  note: string | null
  updatedAtMs: number
  version: number
}

const mockKeys = [
  { id: 'ck_preview_prod', name: '生产环境 Key', enabled: true },
  { id: 'ck_preview_trial', name: '7 天试用 Key', enabled: true },
  { id: 'ck_preview_expired', name: '已到期测试 Key', enabled: true },
  { id: 'ck_preview_disabled', name: '已停用旧 Key', enabled: false },
]

const mockExpirations = new Map<string, MockRecord>([
  [
    'ck_preview_trial',
    {
      expiresAtMs: Date.now() + 5 * 86_400_000,
      note: '客户评估试用',
      updatedAtMs: Date.now() - 3_600_000,
      version: 1,
    },
  ],
  [
    'ck_preview_expired',
    {
      expiresAtMs: Date.now() - 2 * 3_600_000,
      note: '活动结束后自动失效',
      updatedAtMs: Date.now() - 86_400_000,
      version: 2,
    },
  ],
])

function json(value: unknown, status = 200) {
  return Promise.resolve({
    status,
    contentType: 'application/json',
    body: encoder.encode(JSON.stringify(value)).buffer,
  })
}

async function handleRequest(input: PluginManagementRequest) {
  await new Promise(resolve => window.setTimeout(resolve, 60))
  const now = Date.now()

  if (input.method === 'GET' && input.path === 'api/keys') {
    const items: KeyExpirationItem[] = mockKeys.map((key) => {
      const record = mockExpirations.get(key.id)
      if (!record) {
        return {
          ...key,
          status: 'unlimited',
          expiresAtMs: null,
          expiresAtIso: null,
          note: null,
          updatedAtMs: null,
          version: null,
        }
      }
      return {
        ...key,
        status: now >= record.expiresAtMs
          ? 'expired'
          : 'active',
        expiresAtMs: record.expiresAtMs,
        expiresAtIso: new Date(record.expiresAtMs).toISOString(),
        note: record.note,
        updatedAtMs: record.updatedAtMs,
        version: record.version,
      }
    })
    return json({
      serverNowMs: now,
      rejectStatusCode: 403,
      items,
      nextCursor: null,
    })
  }

  if (input.method === 'POST' && input.path === 'api/expiration/set') {
    const body = JSON.parse(input.body ?? '{}') as {
      clientKeyId: string
      expiresAtMs: number
      note?: string | null
      expectedVersion?: number | null
    }
    const existing = mockExpirations.get(body.clientKeyId)
    if ((existing?.version ?? null) !== (body.expectedVersion ?? null)) {
      return json({
        error: { code: 'conflict', message: '过期配置已在其他位置更新，请刷新后重试' },
      }, 409)
    }
    const version = (existing?.version ?? 0) + 1
    const record: MockRecord = {
      expiresAtMs: body.expiresAtMs,
      note: body.note ?? null,
      updatedAtMs: now,
      version,
    }
    mockExpirations.set(body.clientKeyId, record)
    return json({
      clientKeyId: body.clientKeyId,
      status: now >= record.expiresAtMs
        ? 'expired'
        : 'active',
      expiresAtMs: record.expiresAtMs,
      expiresAtIso: new Date(record.expiresAtMs).toISOString(),
      note: record.note,
      updatedAtMs: record.updatedAtMs,
      version: record.version,
      serverNowMs: now,
    })
  }

  if (input.method === 'POST' && input.path === 'api/expiration/clear') {
    const body = JSON.parse(input.body ?? '{}') as {
      clientKeyId: string
      expectedVersion: number
    }
    const existing = mockExpirations.get(body.clientKeyId)
    if (!existing || existing.version !== body.expectedVersion) {
      return json({
        error: { code: 'conflict', message: '过期配置已在其他位置更新，请刷新后重试' },
      }, 409)
    }
    mockExpirations.delete(body.clientKeyId)
    return json({
      clientKeyId: body.clientKeyId,
      deleted: true,
      serverNowMs: now,
    })
  }

  return json({
    error: { code: 'not_found', message: '未找到插件管理接口' },
  }, 404)
}

export function installPreviewHost(): boolean {
  if (!import.meta.env.DEV)
    return false

  const params = new URLSearchParams(window.location.search)
  const theme = params.get('theme') === 'dark'
    ? 'dark'
    : 'light'
  applyTheme(document.documentElement, createTheme({ scheme: theme }))

  const host: PluginHost = {
    version: 2,
    theme,
    request: handleRequest,
  }
  Object.defineProperty(window, 'codexProxyPlugin', {
    configurable: true,
    value: host,
  })
  return true
}
