import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useNavigate } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AppLayout } from '../layout/AppLayout';
import { SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http';
import { MailListScreen } from './MailListScreen';

afterEach(() => { vi.unstubAllGlobals(); });

const mailboxes = [
  { name: 'INBOX', attributes: ['\\Inbox'], messages: 2, unseen: 1 },
  { name: 'Archive', attributes: ['\\Archive'], messages: 0, unseen: 0 },
];
const row = (uid: number, subject: string) => ({
  uid,
  from: 'peer@litterkeep.test',
  to: 'alice@litterkeep.test',
  subject,
  date: 'Sat, 20 Dec 2026 14:05:00 +0300',
  flags: ['\\Seen'],
  hasAttachment: false,
});
const list = (page: number, total: number, messages: unknown[]) => jsonResponse({ mailbox: 'INBOX', page, pageSize: 50, total, messages });
const api = (messages: (url: string) => Response) => (url: string, init?: RequestInit) => {
  if (url === '/api/session') return jsonResponse({ account: 'alice@litterkeep.test' });
  if (url === '/api/mailboxes') return jsonResponse({ mailboxes });
  if (init?.method === 'DELETE') return new Response(null, { status: 204 });
  return url.startsWith('/api/mailboxes/INBOX/messages?')
    ? messages(url)
    : jsonResponse({ error: { code: 'not_found', message: 'not found' } }, 404);
};
function BackButton() {
  const navigate = useNavigate();
  return <button type="button" onClick={() => navigate(-1)}>Назад</button>;
}
const renderList = () => render(
  <MemoryRouter initialEntries={['/mail/INBOX']}>
    <SessionProvider>
      <Routes>
        <Route element={<AppLayout />}>
          <Route path="/mail/:mailbox" element={<MailListScreen />} />
          <Route path="/mail/:mailbox/:uid" element={<div>message</div>} />
        </Route>
      </Routes>
    </SessionProvider>
    <BackButton />
  </MemoryRouter>,
);

describe('MailListScreen', () => {
  it('renders a message row with a link to the message', async () => {
    stubFetch(api(() => list(1, 1, [row(12, 'Invoice')])));
    renderList();
    expect(await screen.findByRole('link', { name: 'Invoice' })).toHaveAttribute('href', '/mail/INBOX/12');
    expect(screen.getByText('peer@litterkeep.test')).toBeInTheDocument();
  });
  it('shows the empty state', async () => {
    stubFetch(api(() => list(1, 0, [])));
    renderList();
    expect(await screen.findByText('Писем нет')).toBeInTheDocument();
  });
  it('switches to the next page', async () => {
    const mock = stubFetch(api((url) => url.includes('page=2') ? list(2, 120, [row(60, 'Second')]) : list(1, 120, [row(70, 'First')])));
    renderList();
    await screen.findByRole('link', { name: 'First' });
    fireEvent.click(screen.getByRole('button', { name: 'Следующая страница' }));
    expect(await screen.findByRole('link', { name: 'Second' })).toBeInTheDocument();
    expect(mock.mock.calls.some(([url]) => String(url).includes('messages?page=2&query='))).toBe(true);
  });
  it('sends DELETE for the selected message and reloads the list', async () => {
    let loads = 0;
    const mock = stubFetch(api(() => { loads += 1; return list(1, 1, [row(12, 'Invoice')]); }));
    renderList();
    await screen.findByRole('link', { name: 'Invoice' });
    fireEvent.click(screen.getByRole('checkbox', { name: 'Выбрать письмо Invoice' }));
    fireEvent.click(screen.getByTitle('Удалить'));
    await waitFor(() => expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/mailboxes/INBOX/messages/12' && init?.method === 'DELETE')).toBe(true));
    await waitFor(() => expect(loads).toBeGreaterThanOrEqual(2));
  });
  it('follows the query again after a search is submitted and the browser goes back', async () => {
    stubFetch(api((url) => url.includes('query=abc') ? list(1, 1, [row(12, 'Invoice')]) : list(1, 0, [])));
    renderList();
    const field = screen.getByLabelText('Поиск писем');
    fireEvent.change(field, { target: { value: 'abc' } });
    const form = field.closest('form');
    if (form !== null) fireEvent.submit(form);
    expect(await screen.findByRole('link', { name: 'Invoice' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Назад' }));
    expect(await screen.findByText('Писем нет')).toBeInTheDocument();
    expect(screen.getByLabelText('Поиск писем')).toHaveValue('');
  });
});
