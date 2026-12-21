import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { AppLayout } from './layout/AppLayout';
import { ComposeScreen } from './screens/ComposeScreen';
import { FiltersScreen } from './screens/FiltersScreen';
import { LoginScreen } from './screens/LoginScreen';
import { MailListScreen } from './screens/MailListScreen';
import { MessageScreen } from './screens/MessageScreen';
import { ProtectedRoute, SessionProvider } from './state/session';

export function AppRoutes() {
  return (
    <Routes>
      <Route path="/login" element={<LoginScreen />} />
      <Route element={<ProtectedRoute />}>
        <Route element={<AppLayout />}>
          <Route path="/" element={<Navigate to="/mail/INBOX" replace />} />
          <Route path="/mail/:mailbox" element={<MailListScreen />} />
          <Route path="/mail/:mailbox/:uid" element={<MessageScreen />} />
          <Route path="/compose" element={<ComposeScreen />} />
          <Route path="/filters" element={<FiltersScreen />} />
        </Route>
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}
export function App() { return <BrowserRouter><SessionProvider><AppRoutes /></SessionProvider></BrowserRouter>; }
