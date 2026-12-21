import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AppLayout } from '../layout/AppLayout';
import { SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http';
import { MessageScreen } from './MessageScreen';

afterEach(() => { vi.unstubAllGlobals(); });

function Probe() {
  const location = useLocation();
  return <div data-testid="location">{location.pathname + location.search}</div>;
}

const detail = {
  uid: 12,
  headers: [{ name: 'Message-ID', value: '<m1@test>' }],
  from: 'Billing <billing@partner.example>',
  to: 'alice@litterkeep.test',
  cc: 'bob@litterkeep.test',
  subject: 'Invoice',
  date: 'Sat, 20 Dec 2026 14:05:00 +0300',
  text: 'Hello',
  html: '<p>Hello</p>',
  flags: ['\\Seen'],
  attachments: [{ section: '2', filename: 'a.pdf', mediaType: 'application/pdf', size: 1024 }],
};
const mailboxes = [
  { name: 'INBOX', attributes: ['\\Inbox'], messages: 1, unseen: 0 },
  { name: 'Archive', attributes: ['\\Archive'], messages: 0, unseen: 0 },
];

const renderMessage = () => {
  stubFetch((url) => url === '/api/session'
    ? jsonResponse({ account: 'alice@litterkeep.test' })
    : url === '/api/mailboxes'
      ? jsonResponse({ mailboxes })
      : jsonResponse(detail));
  return render(
    <MemoryRouter initialEntries={['/mail/INBOX/12']}>
      <SessionProvider>
        <Routes>
          <Route element={<AppLayout />}>
            <Route path="/mail/:mailbox/:uid" element={<MessageScreen />} />
            <Route path="/compose" element={<Probe />} />
          </Route>
        </Routes>
      </SessionProvider>
    </MemoryRouter>,
  );
};

describe('MessageScreen', () => {
  it('renders headers and attachment links', async () => {
    renderMessage();
    expect(await screen.findByRole('heading', { name: 'Invoice' })).toBeInTheDocument();
    expect(screen.getByText(/billing@partner.example/)).toBeInTheDocument();
    expect(screen.getByText(/bob@litterkeep.test/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'a.pdf' })).toHaveAttribute('href', '/api/mailboxes/INBOX/messages/12/parts/2');
  });
  it('shows HTML in a sandboxed iframe without scripts', async () => {
    renderMessage();
    await screen.findByRole('heading', { name: 'Invoice' });
    fireEvent.click(screen.getByRole('button', { name: 'HTML' }));
    const frame = screen.getByTitle('HTML письма');
    expect(frame).toHaveAttribute('sandbox', '');
    expect(frame.getAttribute('sandbox')).not.toContain('allow-scripts');
    expect(frame.getAttribute('sandbox')).not.toContain('allow-same-origin');
  });
  it('opens the reply form with prefilled fields', async () => {
    renderMessage();
    await screen.findByRole('heading', { name: 'Invoice' });
    fireEvent.click(screen.getByTitle('Ответить'));
    const probe = await screen.findByTestId('location');
    const query = new URLSearchParams((probe.textContent ?? '').split('?')[1] ?? '');
    expect(query.get('to')).toBe('billing@partner.example');
    expect(query.get('subject')).toBe('Re: Invoice');
    expect(query.get('body')).toContain('Hello');
    expect(query.get('inReplyTo')).toBe('<m1@test>');
  });
});
