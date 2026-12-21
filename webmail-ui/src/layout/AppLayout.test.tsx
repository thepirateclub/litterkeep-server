import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http';
import { AppLayout } from './AppLayout';

afterEach(() => { vi.unstubAllGlobals(); });

const mailboxes = () => jsonResponse({ mailboxes: [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 12, unseen: 3 }] });
const session = (url: string) => url === '/api/session' ? jsonResponse({ account: 'alice@litterkeep.test' }) : mailboxes();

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
});
