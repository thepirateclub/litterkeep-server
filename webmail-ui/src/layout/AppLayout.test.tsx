import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SessionProvider } from '../state/session';
import { useSession } from '../state/session-context';
import { jsonResponse, stubFetch } from '../test/http';
import { AppLayout } from './AppLayout';

afterEach(() => { vi.unstubAllGlobals(); });

const mailboxes = () => jsonResponse({ mailboxes: [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 12, unseen: 3 }] });
const session = (url: string) => url === '/api/session' ? jsonResponse({ account: 'alice@litterkeep.test' }) : mailboxes();

function AccountProbe() {
  const { account } = useSession();
  return <div data-testid="account">{account ?? 'гость'}</div>;
}

describe('AppLayout', () => {
  it('renders the top bar, folders and the user address', async () => {
    stubFetch(session);
    render(
      <SessionProvider>
        <MemoryRouter initialEntries={['/mail/INBOX']}>
          <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
        </MemoryRouter>
      </SessionProvider>,
    );
    expect(screen.getByText('Litterkeep Web')).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: /Входящие/ })).toBeInTheDocument();
    expect(await screen.findByRole('option', { name: 'Входящие (12)' })).toBeInTheDocument();
    expect(await screen.findByText('alice@litterkeep.test')).toBeInTheDocument();
  });
  it('renders the top bar at a malformed mailbox path', async () => {
    stubFetch(session);
    render(
      <SessionProvider>
        <MemoryRouter initialEntries={['/mail/%E0%A4%A']}>
          <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
        </MemoryRouter>
      </SessionProvider>,
    );
    expect(screen.getByText('Litterkeep Web')).toBeInTheDocument();
    expect(await screen.findByText('alice@litterkeep.test')).toBeInTheDocument();
  });
  it('renders no counts for a folder with null counters', async () => {
    stubFetch((url) => url === '/api/session'
      ? jsonResponse({ account: 'alice@litterkeep.test' })
      : jsonResponse({ mailboxes: [{ name: 'INBOX', attributes: ['\\Inbox'], messages: null, unseen: null }] }));
    const { container } = render(
      <SessionProvider>
        <MemoryRouter initialEntries={['/mail/INBOX']}>
          <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
        </MemoryRouter>
      </SessionProvider>,
    );
    expect(await screen.findByRole('option', { name: 'Входящие' })).toBeInTheDocument();
    expect(container.querySelector('.lk-folder-count')).toBeNull();
    expect(document.body).not.toHaveTextContent('null');
  });
  it('clears the session and leaves for login when logout fails', async () => {
    stubFetch((url, init) => {
      if (url === '/api/session' && init?.method === 'DELETE') return jsonResponse({ error: { code: 'bad_gateway', message: 'нет связи' } }, 502);
      return session(url);
    });
    render(
      <SessionProvider>
        <MemoryRouter initialEntries={['/mail/INBOX']}>
          <AccountProbe />
          <Routes>
            <Route path="/login" element={<div>вход</div>} />
            <Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route>
          </Routes>
        </MemoryRouter>
      </SessionProvider>,
    );
    await waitFor(() => expect(screen.getByTestId('account')).toHaveTextContent('alice@litterkeep.test'));
    fireEvent.click(screen.getByTitle('Выйти'));
    expect(await screen.findByText('вход')).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId('account')).toHaveTextContent('гость'));
  });
});
