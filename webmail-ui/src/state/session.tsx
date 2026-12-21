import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Navigate, Outlet } from 'react-router-dom';
import { command, request } from '../api/client';
import type { Account, SessionRequest } from '../api/types';

interface SessionValue {
  account: string | null;
  loading: boolean;
  refresh: () => Promise<void>;
  login: (account: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
}
const SessionContext = createContext<SessionValue | null>(null);

export function SessionProvider({ children }: { children: ReactNode }) {
  const [account, setAccount] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const refresh = useCallback(async () => {
    setLoading(true);
    try { setAccount((await request<Account>('GET', '/api/session')).account); }
    catch { setAccount(null); }
    finally { setLoading(false); }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);
  const login = useCallback(async (name: string, password: string) => {
    const body: SessionRequest = { account: name, password };
    setAccount((await request<Account>('POST', '/api/session', body)).account);
  }, []);
  const logout = useCallback(async () => { try { await command('DELETE', '/api/session'); } finally { setAccount(null); } }, []);
  const value = useMemo(() => ({ account, loading, refresh, login, logout }), [account, loading, refresh, login, logout]);
  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}
export function useSession(): SessionValue {
  const value = useContext(SessionContext);
  if (value === null) throw new Error('SessionProvider is missing');
  return value;
}
// Защищённый маршрут: пока сессия проверяется, показываем загрузку; без входа уводим на /login.
export function ProtectedRoute() {
  const { account, loading } = useSession();
  if (loading) return <div className="p-4 text-body-secondary">Загрузка...</div>;
  if (account === null) return <Navigate to="/login" replace />;
  return <Outlet />;
}
