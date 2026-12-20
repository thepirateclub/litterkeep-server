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
});
