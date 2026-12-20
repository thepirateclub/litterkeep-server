import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { jsonResponse, stubFetch } from '../test/http';
import { AppLayout } from './AppLayout';

afterEach(() => { vi.unstubAllGlobals(); });

describe('AppLayout', () => {
  it('renders the top bar, folders and the user address', async () => {
    stubFetch((url) => url === '/api/session'
      ? jsonResponse({ account: 'alice@litterkeep.test' })
      : jsonResponse({ mailboxes: [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 12, unseen: 3 }] }));
    render(
      <MemoryRouter initialEntries={['/mail/INBOX']}>
        <Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<div>list</div>} /></Route></Routes>
      </MemoryRouter>,
    );
    expect(screen.getByText('Litterkeep Web')).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: /Входящие/ })).toBeInTheDocument();
    expect(await screen.findByRole('option', { name: 'Входящие (12)' })).toBeInTheDocument();
    expect(screen.getByText('alice@litterkeep.test')).toBeInTheDocument();
  });
});
