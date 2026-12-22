import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AppLayout } from '../layout/AppLayout';
import { SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http';
import { MailListScreen } from './MailListScreen';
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

const renderRoutes = (path: string) => render(
  <MemoryRouter initialEntries={[path]}>
    <SessionProvider>
      <Routes>
        <Route element={<AppLayout />}>
          <Route path="/mail/:mailbox" element={<MailListScreen />} />
          <Route path="/mail/:mailbox/:uid" element={<MessageScreen />} />
          <Route path="/compose" element={<Probe />} />
        </Route>
      </Routes>
    </SessionProvider>
  </MemoryRouter>,
);

const POLICY_META = '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; img-src data:; style-src \'unsafe-inline\'">';

const renderMessage = () => {
  stubFetch((url) => url === '/api/session'
    ? jsonResponse({ account: 'alice@litterkeep.test' })
    : url === '/api/mailboxes'
      ? jsonResponse({ mailboxes })
      : jsonResponse(detail));
  return renderRoutes('/mail/INBOX/12');
};

const renderHtml = async (html: string): Promise<string> => {
  stubFetch((url) => url === '/api/session'
    ? jsonResponse({ account: 'alice@litterkeep.test' })
    : url === '/api/mailboxes'
      ? jsonResponse({ mailboxes })
      : jsonResponse({ ...detail, html }));
  renderRoutes('/mail/INBOX/12');
  await screen.findByRole('heading', { name: 'Invoice' });
  fireEvent.click(screen.getByRole('button', { name: 'HTML' }));
  return screen.getByTitle('HTML письма').getAttribute('srcdoc') ?? '';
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
  it('puts the content security policy into the html srcDoc', async () => {
    renderMessage();
    await screen.findByRole('heading', { name: 'Invoice' });
    fireEvent.click(screen.getByRole('button', { name: 'HTML' }));
    const frame = screen.getByTitle('HTML письма');
    const srcDoc = frame.getAttribute('srcdoc') ?? '';
    expect(srcDoc.startsWith(POLICY_META)).toBe(true);
    expect(srcDoc).toContain('<meta http-equiv="Content-Security-Policy"');
    expect(srcDoc).toContain("default-src 'none'");
    expect(srcDoc).toContain('img-src data:');
    expect(srcDoc).toContain("style-src 'unsafe-inline'");
    expect(srcDoc.indexOf('Content-Security-Policy')).toBeLessThan(srcDoc.indexOf('<p>Hello</p>'));
  });
  it('keeps the policy outside a comment that contains a head tag', async () => {
    const html = '<!-- <head> --><img src="https://t.example/p.gif">';
    const srcDoc = await renderHtml(html);
    expect(srcDoc).toBe(POLICY_META + html);
    expect(srcDoc.indexOf('Content-Security-Policy')).toBeLessThan(srcDoc.indexOf('<!--'));
  });
  it('keeps the policy before an element whose attribute contains a head tag', async () => {
    const html = '<div data-tip="<head>"></div><img src="https://t.example/p.gif">';
    const srcDoc = await renderHtml(html);
    expect(srcDoc).toBe(POLICY_META + html);
    expect(srcDoc.indexOf('Content-Security-Policy')).toBeLessThan(srcDoc.indexOf('<div'));
  });
  it('puts the policy right after a leading doctype and before a following comment', async () => {
    const html = '  <!doctype html><!-- <head> --><html><head></head><body><img src="https://t.example/p.gif"></body></html>';
    const srcDoc = await renderHtml(html);
    expect(srcDoc).toBe('  <!doctype html>' + POLICY_META + '<!-- <head> --><html><head></head><body><img src="https://t.example/p.gif"></body></html>');
    expect(srcDoc.indexOf('Content-Security-Policy')).toBeLessThan(srcDoc.indexOf('<!--'));
  });
  it('puts the policy first when the document has no doctype', async () => {
    const html = '<html><head><title>Письмо</title></head><body><p>Привет</p></body></html>';
    const srcDoc = await renderHtml(html);
    expect(srcDoc).toBe(POLICY_META + html);
    expect(srcDoc.indexOf('Content-Security-Policy')).toBeLessThan(srcDoc.indexOf('<html>'));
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
  it('refreshes folder counters and returns to the list after delete', async () => {
    let mailboxLoads = 0;
    stubFetch((url, init) => {
      if (url === '/api/session') return jsonResponse({ account: 'alice@litterkeep.test' });
      if (url === '/api/mailboxes') {
        mailboxLoads += 1;
        return jsonResponse({ mailboxes });
      }
      if (init?.method === 'DELETE') return new Response(null, { status: 204 });
      if (url.startsWith('/api/mailboxes/INBOX/messages?')) {
        return jsonResponse({ mailbox: 'INBOX', page: 1, pageSize: 50, total: 0, messages: [] });
      }
      return jsonResponse(detail);
    });
    renderRoutes('/mail/INBOX/12');
    await screen.findByRole('heading', { name: 'Invoice' });
    expect(mailboxLoads).toBe(1);
    fireEvent.click(screen.getByTitle('Удалить'));
    expect(await screen.findByText('Писем нет')).toBeInTheDocument();
    await waitFor(() => expect(mailboxLoads).toBe(2));
  });
});
