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
