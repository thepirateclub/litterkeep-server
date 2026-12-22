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
