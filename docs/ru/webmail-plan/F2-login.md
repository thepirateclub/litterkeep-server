# Задача F2: Экран входа

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): там собраны общие ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail-ui/src/state/session-context.ts`, `webmail-ui/src/state/session.tsx`, `webmail-ui/src/screens/LoginScreen.tsx`, `webmail-ui/src/screens/LoginScreen.test.tsx`
- Изменить: `webmail-ui/src/layout/AppLayout.tsx`, `webmail-ui/src/layout/AppLayout.test.tsx`, `webmail-ui/src/App.tsx`

**Интерфейсы:**
- Использует: `ApiError`, `request`, `command` из F1; `Account` из F1; `AppLayout` из F1.
- Предоставляет: `state/session-context.ts` экспортирует `SessionValue`, `SessionContext`, `useSession()` с `{ account, loading, refresh, login, logout }`; `state/session.tsx` экспортирует `SessionProvider`, `ProtectedRoute`; `screens/LoginScreen.tsx` экспортирует `LoginScreen`.

- [ ] **Step 1: Написать падающие тесты**

Создайте `webmail-ui/src/screens/LoginScreen.test.tsx`:
```tsx
import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ProtectedRoute, SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http';
import { LoginScreen } from './LoginScreen';

afterEach(() => { vi.unstubAllGlobals(); });
const denied = () => jsonResponse({ error: { code: 'unauthorized', message: 'нет сессии' } }, 401);

function renderLogin() {
  render(
    <MemoryRouter initialEntries={['/login']}>
      <SessionProvider>
        <Routes><Route path="/login" element={<LoginScreen />} /><Route path="/mail/:mailbox" element={<div>почта</div>} /></Routes>
      </SessionProvider>
    </MemoryRouter>,
  );
}

describe('LoginScreen', () => {
  it('logs in and opens the mailbox', async () => {
    const mock = stubFetch((url, init) => url === '/api/session' && init?.method === 'POST' ? jsonResponse({ account: 'alice@litterkeep.test' }) : denied());
    renderLogin();
    fireEvent.change(screen.getByLabelText('Почта'), { target: { value: 'alice@litterkeep.test' } });
    fireEvent.change(screen.getByLabelText('Пароль'), { target: { value: 'secret' } });
    fireEvent.click(screen.getByRole('button', { name: 'Войти' }));
    expect(await screen.findByText('почта')).toBeInTheDocument();
    expect(mock).toHaveBeenCalledWith('/api/session', expect.objectContaining({ method: 'POST', body: JSON.stringify({ account: 'alice@litterkeep.test', password: 'secret' }) }));
  });
  it('shows the server error message on failed login', async () => {
    stubFetch((url, init) => url === '/api/session' && init?.method === 'POST' ? jsonResponse({ error: { code: 'unauthorized', message: 'Неверный пароль' } }, 401) : denied());
    renderLogin();
    fireEvent.change(screen.getByLabelText('Почта'), { target: { value: 'alice@litterkeep.test' } });
    fireEvent.change(screen.getByLabelText('Пароль'), { target: { value: 'bad' } });
    fireEvent.click(screen.getByRole('button', { name: 'Войти' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Неверный пароль');
  });
  it('redirects an unauthorized user to the login screen', async () => {
    stubFetch(denied);
    render(
      <MemoryRouter initialEntries={['/mail/INBOX']}>
        <SessionProvider>
          <Routes>
            <Route path="/login" element={<LoginScreen />} />
            <Route element={<ProtectedRoute />}><Route path="/mail/:mailbox" element={<div>почта</div>} /></Route>
          </Routes>
        </SessionProvider>
      </MemoryRouter>,
    );
    expect(await screen.findByRole('button', { name: 'Войти' })).toBeInTheDocument();
    expect(screen.queryByText('почта')).not.toBeInTheDocument();
  });
});
```
Запуск: `npm test '--' --run src/screens/LoginScreen.test.tsx`
Ожидается: FAIL, `Failed to resolve import "../state/session" from "src/screens/LoginScreen.test.tsx". Does the file exist?`.

- [ ] **Step 2: Написать состояние сессии**

Создайте `webmail-ui/src/state/session-context.ts`:
```ts
import { createContext, useContext } from 'react';

export interface SessionValue {
  account: string | null;
  loading: boolean;
  refresh: () => Promise<void>;
  login: (account: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
}
export const SessionContext = createContext<SessionValue | null>(null);
export function useSession(): SessionValue {
  const value = useContext(SessionContext);
  if (value === null) throw new Error('SessionProvider is missing');
  return value;
}
```
Создайте `webmail-ui/src/state/session.tsx`:
```tsx
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Navigate, Outlet } from 'react-router-dom';
import { command, request } from '../api/client';
import type { Account, SessionRequest } from '../api/types';
import { SessionContext, useSession, type SessionValue } from './session-context';

export function SessionProvider({ children }: { children: ReactNode }) {
  const [account, setAccount] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const fetchAccount = useCallback(async (): Promise<string | null> => {
    try { return (await request<Account>('GET', '/api/session')).account; }
    catch { return null; }
  }, []);
  const applyAccount = useCallback((value: string | null) => { setAccount(value); setLoading(false); }, []);
  const refresh = useCallback(async () => {
    setLoading(true);
    applyAccount(await fetchAccount());
  }, [fetchAccount, applyAccount]);
  useEffect(() => { void fetchAccount().then(applyAccount); }, [fetchAccount, applyAccount]);
  const login = useCallback(async (name: string, password: string) => {
    const body: SessionRequest = { account: name, password };
    setAccount((await request<Account>('POST', '/api/session', body)).account);
  }, []);
  const logout = useCallback(async () => { try { await command('DELETE', '/api/session'); } finally { setAccount(null); } }, []);
  const value = useMemo<SessionValue>(() => ({ account, loading, refresh, login, logout }), [account, loading, refresh, login, logout]);
  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}
// Защищённый маршрут: пока сессия проверяется, показываем загрузку; без входа уводим на /login.
export function ProtectedRoute() {
  const { account, loading } = useSession();
  if (loading) return <div className="p-4 text-body-secondary">Загрузка...</div>;
  if (account === null) return <Navigate to="/login" replace />;
  return <Outlet />;
}
```
- [ ] **Step 3: Написать экран входа**

Создайте `webmail-ui/src/screens/LoginScreen.tsx`:
```tsx
import { useState, type FormEvent } from 'react';
import { useNavigate } from 'react-router-dom';
import { ApiError } from '../api/client';
import { useSession } from '../state/session-context';

export function LoginScreen() {
  const { login } = useSession();
  const navigate = useNavigate();
  const [account, setAccount] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setError(''); setBusy(true);
    try { await login(account, password); navigate('/mail/INBOX', { replace: true }); }
    catch (cause) { setError(cause instanceof ApiError ? cause.message : 'Не удалось войти'); }
    finally { setBusy(false); }
  };
  return (
    <main className="container py-5" style={{ maxWidth: '420px' }}>
      <div className="text-center mb-4">
        <div className="lk-brand-mark mx-auto mb-3"><i className="bi bi-envelope-paper-fill" /></div>
        <h1 className="h4 mb-1">Litterkeep Web</h1>
        <p className="text-body-secondary mb-0">Почта вашего сервера</p>
      </div>
      <div className="card shadow-sm border-0"><div className="card-body p-4">
        <form onSubmit={submit}>
          <div className="mb-3">
            <label className="form-label" htmlFor="email">Почта</label>
            <input id="email" type="email" className="form-control" placeholder="alice@litterkeep.test" value={account} onChange={(event) => setAccount(event.target.value)} required autoComplete="username" />
          </div>
          <div className="mb-3">
            <label className="form-label" htmlFor="password">Пароль</label>
            <input id="password" type="password" className="form-control" value={password} onChange={(event) => setPassword(event.target.value)} required autoComplete="current-password" />
          </div>
          {error !== '' && <div className="alert alert-danger py-2" role="alert">{error}</div>}
          <button type="submit" className="btn btn-primary w-100" disabled={busy}>Войти</button>
        </form>
      </div></div>
    </main>
  );
}
```
- [ ] **Step 4: Связать раскладку с сессией и настроить маршруты экранов**

В `webmail-ui/src/layout/AppLayout.tsx`:
- Замените импорт типов на `import type { Mailbox, MailboxList } from '../api/types';` и добавьте `import { useSession } from '../state/session-context';`. Удалите импорты `Account` и `useLocation`, они становятся неиспользуемыми.
- Удалите `const [account, setAccount] = useState('');` и добавьте `const { account, logout } = useSession();` рядом с `useNavigate`.
- Замените `const current = decodeURIComponent(location.pathname.split('/')[2] ?? '');` на `const params = useParams();` и `const current = params.mailbox ?? '';`: react-router уже декодирует параметр маршрута, поэтому повторное декодирование не применяется. `mailPath` сохраняет `encodeURIComponent`.
- Замените всё тело `useEffect` одной строкой: `useEffect(() => { void load(); }, [load]);`.
- Замените блок аватара и адреса в верхней панели на:
```tsx
<span className="lk-avatar">{(account ?? '').slice(0, 1).toUpperCase()}</span>
<span className="small text-body-secondary d-none d-md-inline">{account ?? ''}</span>
<button type="button" className="btn btn-sm btn-light border" title="Выйти" onClick={() => { void logout().catch(() => undefined); navigate('/login', { replace: true }); }}><i className="bi bi-box-arrow-right" /></button>
```
Теперь раскладка читает аккаунт через `useSession()`, который вне провайдера бросает исключение, поэтому тест F1 должен рендериться внутри него. В `webmail-ui/src/layout/AppLayout.test.tsx` добавьте `import { SessionProvider } from '../state/session';` и замените вызов `render(` на:

```tsx
    render(
      <SessionProvider>
        <MemoryRouter initialEntries={['/mail/INBOX']}>
          <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
        </MemoryRouter>
      </SessionProvider>,
    );
```

Добавьте также тест в `webmail-ui/src/layout/AppLayout.test.tsx`, который рендерит раскладку на битом пути вроде `/mail/%E0%A4%A` и проверяет, что верхняя панель всё равно отрисована, чтобы параметр маршрута не бросал исключение при рендере. Добавьте туда же тест, где `DELETE /api/session` завершается ошибкой, и проверьте, что клик по кнопке выхода всё равно уводит на `/login` и очищает аккаунт сессии.

Заглушка уже отвечает на `/api/session` как `{ account: 'alice@litterkeep.test' }`, поэтому проверки не меняются.

Замените `webmail-ui/src/App.tsx`:
```tsx
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { AppLayout } from './layout/AppLayout';
import { LoginScreen } from './screens/LoginScreen';
import { ProtectedRoute, SessionProvider } from './state/session';

export function AppRoutes() {
  return (
    <Routes>
      <Route path="/login" element={<LoginScreen />} />
      <Route element={<ProtectedRoute />}>
        <Route path="/" element={<Navigate to="/mail/INBOX" replace />} />
        <Route path="/mail/:mailbox" element={<AppLayout />} />
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}
export function App() { return <BrowserRouter><SessionProvider><AppRoutes /></SessionProvider></BrowserRouter>; }
```
- [ ] **Step 5: Запустить тесты и сборку**

Запуск: `npm test '--' --run` из `webmail-ui`
Ожидается: PASS, 12 тестов в 3 файлах (5 в `client.test.ts`, 4 в `AppLayout.test.tsx`, 3 в `LoginScreen.test.tsx`).
Запуск: `npm run build`
Ожидается: PASS, ошибок TypeScript нет.

- [ ] **Step 6: Сделать коммит**
```powershell
git add webmail-ui
git commit -m "feat: add webmail login screen"
```
