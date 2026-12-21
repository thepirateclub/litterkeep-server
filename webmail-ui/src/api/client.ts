// Обёртка над fetch: куки сессии, JSON и единый формат ошибок сервера.
export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  constructor(status: number, code: string, message: string) { super(message); this.name = 'ApiError'; this.status = status; this.code = code; }
}
interface ErrorBody { error: { code: string; message: string } }
function isErrorBody(value: unknown): value is ErrorBody {
  if (typeof value !== 'object' || value === null || !('error' in value)) return false;
  const error = value.error;
  return typeof error === 'object' && error !== null && 'code' in error && 'message' in error && typeof error.code === 'string' && typeof error.message === 'string';
}
async function perform(method: string, path: string, body?: unknown): Promise<Response> {
  const headers = body === undefined ? undefined : { 'Content-Type': 'application/json' };
  let response: Response;
  try { response = await fetch(path, { method, credentials: 'same-origin', headers, body: body === undefined ? undefined : JSON.stringify(body) }); }
  catch { throw new ApiError(0, 'network', 'Нет связи с сервером'); }
  if (response.ok) return response;
  const parsed: unknown = await response.json().catch(() => null);
  if (response.status === 413) {
    const code = isErrorBody(parsed) ? parsed.error.code : 'http_' + response.status;
    throw new ApiError(response.status, code, 'Письмо слишком большое');
  }
  if (isErrorBody(parsed)) throw new ApiError(response.status, parsed.error.code, parsed.error.message);
  throw new ApiError(response.status, 'http_' + response.status, response.statusText || 'HTTP ' + response.status);
}
export async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const response = await perform(method, path, body);
  try { return (await response.json()) as T; }
  catch { throw new ApiError(response.status, 'bad_response', 'Ответ сервера не является JSON'); }
}
// Команда без тела ответа: 204 от эндпоинтов flags, move, delete, session.
export async function command(method: string, path: string, body?: unknown): Promise<void> { await perform(method, path, body); }
