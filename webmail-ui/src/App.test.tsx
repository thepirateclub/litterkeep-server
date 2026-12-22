import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AppRoutes } from './App';
import { SessionProvider } from './state/session';
import { jsonResponse, stubFetch } from './test/http';

afterEach(() => { vi.unstubAllGlobals(); });

const mailboxes = [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 1, unseen: 1 }];
const summary = {
  uid: 12,
  from: 'Billing <billing@partner.example>',
  to: 'alice@litterkeep.test',
  subject: 'Invoice',
  date: 'Sat, 20 Dec 2026 14:05:00 +0300',
  flags: ['\\Seen'],
  hasAttachment: false,
};
const detail = {
  uid: 12,
  headers: [],
  from: 'Billing <billing@partner.example>',
  to: 'alice@litterkeep.test',
  cc: '',
  subject: 'Invoice',
  date: 'Sat, 20 Dec 2026 14:05:00 +0300',
  text: 'Hello',
  html: null,
  flags: ['\\Seen'],
  attachments: [],
};

const api = (url: string) => {
  if (url === '/api/session') return jsonResponse({ account: 'alice@litterkeep.test' });
  if (url === '/api/mailboxes') return jsonResponse({ mailboxes });
  if (url.startsWith('/api/mailboxes/INBOX/messages?')) {
    return jsonResponse({ mailbox: 'INBOX', page: 1, pageSize: 50, total: 1, messages: [summary] });
  }
  if (url === '/api/mailboxes/INBOX/messages/12') return jsonResponse(detail);
  return jsonResponse({ error: { code: 'not_found', message: 'не найдено' } }, 404);
};

const renderAt = (path: string) => render(
  <MemoryRouter initialEntries={[path]}>
    <SessionProvider><AppRoutes /></SessionProvider>
  </MemoryRouter>,
);

describe('AppRoutes', () => {
  it('shows the list at /mail/:mailbox and the message screen at /mail/:mailbox/:uid', async () => {
    stubFetch(api);
    const list = renderAt('/mail/INBOX');
    expect(await screen.findByRole('link', { name: 'Invoice' })).toHaveAttribute('href', '/mail/INBOX/12');
    list.unmount();
    renderAt('/mail/INBOX/12');
    expect(await screen.findByRole('heading', { name: 'Invoice' })).toBeInTheDocument();
  });
});
