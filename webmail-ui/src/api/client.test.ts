import { afterEach, describe, expect, it, vi } from 'vitest';
import { jsonResponse, stubFetch } from '../test/http';
import { ApiError, request } from './client';

afterEach(() => { vi.unstubAllGlobals(); });

describe('request', () => {
  it('returns parsed JSON on success', async () => {
    const mock = stubFetch(() => jsonResponse({ account: 'alice@litterkeep.test' }));
    const data = await request<{ account: string }>('GET', '/api/session');
    expect(data.account).toBe('alice@litterkeep.test');
    expect(mock).toHaveBeenCalledWith('/api/session', expect.objectContaining({ method: 'GET', credentials: 'same-origin' }));
  });
  it('throws ApiError with the server code on 401', async () => {
    stubFetch(() => jsonResponse({ error: { code: 'unauthorized', message: 'Требуется вход' } }, 401));
    const failure = request('GET', '/api/mailboxes');
    await expect(failure).rejects.toBeInstanceOf(ApiError);
    await expect(failure).rejects.toMatchObject({ code: 'unauthorized', message: 'Требуется вход', status: 401 });
  });
  it('throws ApiError when a success response is not JSON', async () => {
    stubFetch(() => new Response('<html></html>', { status: 200, headers: { 'Content-Type': 'text/html' } }));
    await expect(request('GET', '/api/mailboxes')).rejects.toMatchObject({ code: 'bad_response' });
  });
  it('localizes a 413 with the JSON error envelope', async () => {
    stubFetch(() => jsonResponse({ error: { code: 'payload_too_large', message: 'request body is too large' } }, 413));
    const failure = request('POST', '/api/messages');
    await expect(failure).rejects.toBeInstanceOf(ApiError);
    await expect(failure).rejects.toMatchObject({ status: 413, code: 'payload_too_large', message: 'Письмо слишком большое' });
  });
  it('localizes a 413 without the JSON error envelope', async () => {
    stubFetch(() => new Response('too large', { status: 413, headers: { 'Content-Type': 'text/plain' } }));
    const failure = request('POST', '/api/messages');
    await expect(failure).rejects.toBeInstanceOf(ApiError);
    await expect(failure).rejects.toMatchObject({ status: 413, code: 'http_413', message: 'Письмо слишком большое' });
  });
});
