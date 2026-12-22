# Task F2: Login screen

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail-ui/src/state/session-context.ts`, `webmail-ui/src/state/session.tsx`, `webmail-ui/src/screens/LoginScreen.tsx`, `webmail-ui/src/screens/LoginScreen.test.tsx`
- Modify: `webmail-ui/src/layout/AppLayout.tsx`, `webmail-ui/src/layout/AppLayout.test.tsx`, `webmail-ui/src/App.tsx`

**Interfaces:**
- Consumes: `ApiError`, `request`, `command` from F1; `Account` from F1; `AppLayout` from F1.
- Produces: `state/session-context.ts` exports `SessionValue`, `SessionContext`, `useSession()` with `{ account, loading, refresh, login, logout }`; `state/session.tsx` exports `SessionProvider`, `ProtectedRoute`; `screens/LoginScreen.tsx` exports `LoginScreen`.

- [ ] **Step 1: Write the failing tests**

Create `webmail-ui/src/screens/LoginScreen.test.tsx`:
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
Run: `npm test '--' --run src/screens/LoginScreen.test.tsx`
Expected: FAIL, `Failed to resolve import "../state/session" from "src/screens/LoginScreen.test.tsx". Does the file exist?`.

- [ ] **Step 2: Write the session state**

Create `webmail-ui/src/state/session-context.ts`:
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
Create `webmail-ui/src/state/session.tsx`:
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
- [ ] **Step 3: Write the login screen**

Create `webmail-ui/src/screens/LoginScreen.tsx`:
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
- [ ] **Step 4: Connect the layout to the session and route the screens**

In `webmail-ui/src/layout/AppLayout.tsx`:
- Replace the type import with `import type { Mailbox, MailboxList } from '../api/types';` and add `import { useSession } from '../state/session-context';`. Remove the `Account` and `useLocation` imports, since both become unused.
- Remove `const [account, setAccount] = useState('');` and add `const { account, logout } = useSession();` next to `useNavigate`.
- Replace `const current = decodeURIComponent(location.pathname.split('/')[2] ?? '');` with `const params = useParams();` and `const current = params.mailbox ?? '';`: react-router already decodes the route parameter, so no second decode is applied. `mailPath` keeps `encodeURIComponent`.
- Replace the whole `useEffect` body with one line: `useEffect(() => { void load(); }, [load]);`.
- Replace the avatar and address block in the top bar with:
```tsx
<span className="lk-avatar">{(account ?? '').slice(0, 1).toUpperCase()}</span>
<span className="small text-body-secondary d-none d-md-inline">{account ?? ''}</span>
<button type="button" className="btn btn-sm btn-light border" title="Выйти" onClick={() => { void logout().catch(() => undefined); navigate('/login', { replace: true }); }}><i className="bi bi-box-arrow-right" /></button>
```
The layout now reads the account through `useSession()`, which throws outside the provider, so the test of F1 must render inside it. In `webmail-ui/src/layout/AppLayout.test.tsx` add `import { SessionProvider } from '../state/session';` and replace the `render(` call with:

```tsx
    render(
      <SessionProvider>
        <MemoryRouter initialEntries={['/mail/INBOX']}>
          <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
        </MemoryRouter>
      </SessionProvider>,
    );
```

Also add a test to `webmail-ui/src/layout/AppLayout.test.tsx` that renders the layout at a malformed path such as `/mail/%E0%A4%A` and asserts that the top bar still renders, so the route parameter never throws during render. Add one more test there where `DELETE /api/session` fails, and assert that clicking the exit button still navigates to `/login` and clears the session account.

The stub already answers `/api/session` with `{ account: 'alice@litterkeep.test' }`, so the assertions stay the same.

Replace `webmail-ui/src/App.tsx`:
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
- [ ] **Step 5: Run the tests and the build**

Run: `npm test '--' --run` from `webmail-ui`
Expected: PASS, 12 tests in 3 files (5 in `client.test.ts`, 4 in `AppLayout.test.tsx`, 3 in `LoginScreen.test.tsx`).
Run: `npm run build`
Expected: PASS, no TypeScript errors.

- [ ] **Step 6: Commit**
```powershell
git add webmail-ui
git commit -m "feat: add webmail login screen"
```
