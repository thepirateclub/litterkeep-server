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
