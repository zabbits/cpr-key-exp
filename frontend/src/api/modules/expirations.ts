import type {
  ClearExpirationInput,
  ClearExpirationResponse,
  KeyListResponse,
  SetExpirationInput,
  SetExpirationResponse,
} from '../types'
import request from '../request'

export function listKeyExpirations(params?: { cursor?: string, limit?: number }): Promise<KeyListResponse> {
  return request<KeyListResponse>({
    method: 'GET',
    url: 'api/keys',
    query: {
      cursor: params?.cursor,
      limit: params?.limit,
    },
  })
}

export function setKeyExpiration(input: SetExpirationInput): Promise<SetExpirationResponse> {
  return request<SetExpirationResponse>({
    method: 'POST',
    url: 'api/expiration/set',
    data: input,
  })
}

export function clearKeyExpiration(input: ClearExpirationInput): Promise<ClearExpirationResponse> {
  return request<ClearExpirationResponse>({
    method: 'POST',
    url: 'api/expiration/clear',
    data: input,
  })
}
