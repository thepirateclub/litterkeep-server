# Задача F1: Каркас фронтенда

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): там собраны общие ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail-ui/` (шаблон Vite React + TypeScript), `webmail-ui/vite.config.ts`, `webmail-ui/index.html`, `webmail-ui/src/main.tsx`, `webmail-ui/src/App.tsx`, `webmail-ui/src/test/setup.ts`, `webmail-ui/src/test/http.ts`, `webmail-ui/src/api/types.ts`, `webmail-ui/src/api/client.ts`, `webmail-ui/src/api/client.test.ts`, `webmail-ui/src/layout/layout-context.ts`, `webmail-ui/src/layout/folders.ts`, `webmail-ui/src/layout/AppLayout.tsx`, `webmail-ui/src/layout/AppLayout.test.tsx`, `webmail-ui/src/styles/litterkeep.css`

**Интерфейсы:**
- Использует: ничего.
- Предоставляет: `api/client.ts` экспортирует `ApiError`, `request<T>(method, path, body?)`, `command(method, path, body?)`; `api/types.ts` экспортирует DTO для всех форм JSON; `layout/layout-context.ts` экспортирует `LayoutContextValue` и `useLayout()`; `layout/folders.ts` экспортирует `folderLabel`, `folderIcon`, `folderCount`, `mailPath`; `layout/AppLayout.tsx` экспортирует `AppLayout`; `App.tsx` экспортирует `App` и `AppRoutes`.

- [ ] **Step 1: Создать проект Vite и установить зависимости**

Выполните из корня репозитория:
```powershell
npm create vite@latest webmail-ui -- --template react-ts
Set-Location webmail-ui
npm i bootstrap@5.3.3 bootstrap-icons@1.11.3 react-router-dom
npm i -D vitest @testing-library/react @testing-library/jest-dom jsdom
npm pkg set scripts.test="vitest"
Remove-Item -Recurse -Force src/assets
Remove-Item -Force src/App.css, src/index.css, public/vite.svg
New-Item -ItemType Directory -Force src/api, src/layout, src/styles, src/test | Out-Null
Copy-Item ..\docs\design\webmail\mockups\litterkeep.css src\styles\litterkeep.css
Set-Location ..
```
Замените `webmail-ui/vite.config.ts`:
```ts
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  test: { environment: 'jsdom', globals: true, setupFiles: './src/test/setup.ts' },
});
```
Замените `webmail-ui/index.html`:
```html
<!doctype html>
<html lang="ru">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Litterkeep Web</title>
  </head>
  <body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body>
</html>
```
Создайте `webmail-ui/src/test/setup.ts` с содержимым `import '@testing-library/jest-dom/vitest';`.

Создайте `webmail-ui/src/test/http.ts`:
```ts
import { vi } from 'vitest';

export function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

export function stubFetch(handler: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const mock = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => handler(String(input), init));
  vi.stubGlobal('fetch', mock);
  return mock;
}
```
- [ ] **Step 2: Написать падающие тесты**

Создайте `webmail-ui/src/api/client.test.ts`:
```ts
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
```
Создайте `webmail-ui/src/layout/AppLayout.test.tsx`:
```tsx
import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { jsonResponse, stubFetch } from '../test/http';
import { AppLayout } from './AppLayout';

afterEach(() => { vi.unstubAllGlobals(); });

describe('AppLayout', () => {
  it('renders the top bar, folders and the user address', async () => {
    stubFetch((url) => url === '/api/session'
      ? jsonResponse({ account: 'alice@litterkeep.test' })
      : jsonResponse({ mailboxes: [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 12, unseen: 3 }] }));
    render(
      <MemoryRouter initialEntries={['/mail/INBOX']}>
        <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
      </MemoryRouter>,
    );
    expect(screen.getByText('Litterkeep Web')).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: /Входящие/ })).toBeInTheDocument();
    expect(await screen.findByRole('option', { name: 'Входящие (12)' })).toBeInTheDocument();
    expect(screen.getByText('alice@litterkeep.test')).toBeInTheDocument();
  });
});
```
Запуск: `npm test -- --run src/api/client.test.ts` из `webmail-ui`
Ожидается: FAIL, `Failed to resolve import "./client" from "src/api/client.test.ts". Does the file exist?`.
Запуск: `npm test -- --run src/layout/AppLayout.test.tsx`
Ожидается: FAIL, `Failed to resolve import "./AppLayout" from "src/layout/AppLayout.test.tsx". Does the file exist?`.

- [ ] **Step 3: Написать клиент и типы DTO**
Создайте `webmail-ui/src/api/client.ts`:
```ts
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
```
Создайте `webmail-ui/src/api/types.ts`:
```ts
// DTO JSON API: имена полей совпадают с разделом JSON shapes в README плана.
export interface Account { account: string }
export interface Mailbox { name: string; attributes: string[]; messages: number; unseen: number }
export interface MailboxList { mailboxes: Mailbox[] }
export interface MessageSummary { uid: number; from: string; to: string; subject: string; date: string; flags: string[]; hasAttachment: boolean }
export interface MessageList { mailbox: string; page: number; pageSize: number; total: number; messages: MessageSummary[] }
export interface HeaderEntry { name: string; value: string }
export interface Attachment { section: string; filename: string; mediaType: string; size: number | null }
export interface MessageDetail { uid: number; headers: HeaderEntry[]; from: string; to: string; cc: string; subject: string; date: string; text: string | null; html: string | null; flags: string[]; attachments: Attachment[] }
export interface FlagChange { add: string[]; remove: string[] }
export interface MoveRequest { destination: string }
export interface OutgoingAttachment { filename: string; mediaType: string; content: string }
export interface OutgoingMessage { to: string[]; cc: string[]; bcc: string[]; subject: string; text: string; inReplyTo: string | null; references: string[]; attachments: OutgoingAttachment[] }
export interface SentResult { sentUid: number }
export interface DraftRef { mailbox: string; uid: number }
export interface Script { name: string; active: boolean }
export interface ActiveScript { name: string; source: string }
export interface FiltersResponse { scripts: Script[]; active: ActiveScript | null }
```
- [ ] **Step 4: Написать компонент раскладки**
Создайте `webmail-ui/src/layout/layout-context.ts`:
```ts
import { useOutletContext } from 'react-router-dom';
import type { Mailbox } from '../api/types';

export interface LayoutContextValue { folders: Mailbox[]; refreshToken: number; refresh: () => void }
export function useLayout(): LayoutContextValue { return useOutletContext<LayoutContextValue>(); }
```
Создайте `webmail-ui/src/layout/folders.ts`:
```ts
import type { Mailbox } from '../api/types';

// Русские подписи и иконки по SPECIAL-USE атрибутам папок.
const LABELS: Record<string, string> = { '\\Inbox': 'Входящие', '\\Sent': 'Отправленные', '\\Drafts': 'Черновики', '\\Trash': 'Корзина', '\\Junk': 'Спам', '\\Archive': 'Архив' };
const ICONS: Record<string, string> = { '\\Inbox': 'bi-inbox', '\\Sent': 'bi-send', '\\Drafts': 'bi-file-earmark-text', '\\Trash': 'bi-trash', '\\Junk': 'bi-exclamation-octagon', '\\Archive': 'bi-archive' };
function pick(map: Record<string, string>, folder: Mailbox): string | undefined {
  for (const attribute of folder.attributes) { const value = map[attribute]; if (value !== undefined) return value; }
  return undefined;
}
export function folderLabel(folder: Mailbox): string { return pick(LABELS, folder) ?? folder.name; }
export function folderIcon(folder: Mailbox): string { return 'bi ' + (pick(ICONS, folder) ?? 'bi-folder2'); }
export function mailPath(folder: string): string { return '/mail/' + encodeURIComponent(folder); }
// Счётчик папки: сервер может прислать null, такой счётчик не показываем.
export function folderCount(value: number | null): number | null { return value !== null && value > 0 ? value : null; }
```
Создайте `webmail-ui/src/layout/AppLayout.tsx`:
```tsx
import { useCallback, useEffect, useMemo, useState } from 'react';
import { Link, NavLink, Outlet, useLocation, useNavigate } from 'react-router-dom';
import { request } from '../api/client';
import type { Account, Mailbox, MailboxList } from '../api/types';
import { folderCount, folderIcon, folderLabel, mailPath } from './folders';
import type { LayoutContextValue } from './layout-context';

export function AppLayout() {
  const [folders, setFolders] = useState<Mailbox[]>([]);
  const [account, setAccount] = useState('');
  const [refreshToken, setRefreshToken] = useState(0);
  const location = useLocation();
  const navigate = useNavigate();
  const load = useCallback(async () => {
    try { setFolders((await request<MailboxList>('GET', '/api/mailboxes')).mailboxes); } catch { setFolders([]); }
  }, []);
  useEffect(() => {
    void load();
    request<Account>('GET', '/api/session').then((data) => setAccount(data.account)).catch(() => setAccount(''));
  }, [load]);
  const refresh = useCallback(() => { setRefreshToken((value) => value + 1); void load(); }, [load]);
  const context = useMemo<LayoutContextValue>(() => ({ folders, refreshToken, refresh }), [folders, refreshToken, refresh]);
  const current = decodeURIComponent(location.pathname.split('/')[2] ?? '');
  return (
    <>
      <header className="lk-topbar border-bottom bg-body d-flex align-items-center gap-3 px-3">
        <Link className="d-flex align-items-center gap-2 text-decoration-none text-body" to={mailPath('INBOX')}>
          <span className="lk-avatar" style={{ backgroundColor: '#1f6feb', color: '#fff' }}><i className="bi bi-envelope-paper-fill" /></span>
          <span className="fw-semibold">Litterkeep Web</span>
        </Link>
        <div className="ms-auto d-flex align-items-center gap-2">
          <button type="button" className="btn btn-sm btn-light border" title="Обновить" onClick={refresh}><i className="bi bi-arrow-clockwise" /></button>
          <span className="lk-avatar">{account.slice(0, 1).toUpperCase()}</span>
          <span className="small text-body-secondary d-none d-md-inline">{account}</span>
        </div>
      </header>
      <div className="lk-mobile-folders border-bottom px-3 py-2 bg-body-tertiary">
        <select className="form-select form-select-sm" aria-label="Папка" value={current} onChange={(event) => navigate(mailPath(event.target.value))}>
          {folders.map((folder) => { const count = folderCount(folder.messages); return <option key={folder.name} value={folder.name}>{folderLabel(folder)}{count !== null ? ' (' + count + ')' : ''}</option>; })}
        </select>
      </div>
      <div className="lk-layout">
        <nav className="lk-sidebar p-3">
          <Link className="btn btn-primary w-100 mb-3" to="/compose"><i className="bi bi-pencil-square me-2" />Написать</Link>
          <div className="text-uppercase small text-body-secondary fw-semibold mb-1">Почта</div>
          {folders.map((folder) => {
            const count = folderCount(folder.messages);
            return (
              <Link key={folder.name} className={'lk-folder-link' + (current === folder.name ? ' active' : '')} to={mailPath(folder.name)}>
                <i className={folderIcon(folder)} />{folderLabel(folder)}{count !== null && <span className="lk-folder-count">{count}</span>}
              </Link>
            );
          })}
          <div className="text-uppercase small text-body-secondary fw-semibold mt-4 mb-1">Настройки</div>
          <NavLink className={({ isActive }) => 'lk-folder-link' + (isActive ? ' active' : '')} to="/filters"><i className="bi bi-funnel" />Фильтры</NavLink>
        </nav>
        <main className="lk-main d-flex flex-column"><Outlet context={context} /></main>
      </div>
    </>
  );
}
```
- [ ] **Step 5: Подключить маршрутизацию и точку входа**

Замените `webmail-ui/src/App.tsx`:
```tsx
import { BrowserRouter, Route, Routes } from 'react-router-dom';
import { AppLayout } from './layout/AppLayout';

export function AppRoutes() { return <Routes><Route path="/" element={<AppLayout />} /></Routes>; }
export function App() { return <BrowserRouter><AppRoutes /></BrowserRouter>; }
```
Замените `webmail-ui/src/main.tsx`:
```tsx
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import 'bootstrap/dist/css/bootstrap.min.css';
import 'bootstrap-icons/font/bootstrap-icons.min.css';
import './styles/litterkeep.css';
import { App } from './App';

const root = document.getElementById('root');
if (root !== null) createRoot(root).render(<StrictMode><App /></StrictMode>);
```
- [ ] **Step 6: Запустить тесты и сборку**

Запуск: `npm test -- --run` из `webmail-ui`
Ожидается: PASS, 27 тестов в 7 файлах (5 в `client.test.ts`, 4 в `AppLayout.test.tsx`, 1 в `App.test.tsx`, 3 в `LoginScreen.test.tsx`, 5 в `MailListScreen.test.tsx`, 4 в `MessageScreen.test.tsx`, 5 в `ComposeScreen.test.tsx`).
Запуск: `npm run build`
Ожидается: PASS, `tsc -b` не сообщает об ошибках, а Vite записывает `dist/`.

- [ ] **Step 7: Сделать коммит**
```powershell
git add webmail-ui
git commit -m "feat: add webmail frontend scaffold"
```
