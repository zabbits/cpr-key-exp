export interface PluginManagementRequest {
  method: 'GET' | 'POST'
  path: string
  query?: string
  contentType?: string
  body?: string
}

export interface PluginManagementReply {
  status: number
  contentType: string
  body: ArrayBuffer
}

export interface PluginHost {
  readonly version: 2
  readonly theme: 'light' | 'dark'
  request: (input: PluginManagementRequest) => Promise<PluginManagementReply>
}

export type ExpirationStatus = 'unlimited' | 'active' | 'expired'

export interface KeyExpirationItem {
  id: string
  name: string
  enabled: boolean
  status: ExpirationStatus
  expiresAtMs: number | null
  expiresAtIso: string | null
  note: string | null
  updatedAtMs: number | null
  version: number | null
}

export interface KeyListResponse {
  serverNowMs: number
  rejectStatusCode: number
  items: KeyExpirationItem[]
  nextCursor: string | null
}

export interface SetExpirationInput {
  clientKeyId: string
  expiresAtMs: number
  note?: string | null
  expectedVersion?: number | null
}

export interface SetExpirationResponse {
  clientKeyId: string
  status: ExpirationStatus
  expiresAtMs: number
  expiresAtIso: string
  note: string | null
  updatedAtMs: number
  version: number
  serverNowMs: number
}

export interface ClearExpirationInput {
  clientKeyId: string
  expectedVersion: number
}

export interface ClearExpirationResponse {
  clientKeyId: string
  deleted: boolean
  serverNowMs: number
}
