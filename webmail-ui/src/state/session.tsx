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
