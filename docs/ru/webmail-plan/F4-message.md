# Задача F4: Просмотр письма

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): там собраны общие ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail-ui/src/screens/MessageScreen.tsx`, `webmail-ui/src/screens/MessageScreen.test.tsx`
- Изменить: `webmail-ui/src/App.tsx`

**Интерфейсы:**
- Использует: `request`, `command`, `MessageDetail`, `MoveRequest` из F1; `useLayout`, `folderLabel`, `mailPath` из F1; `MailListScreen` из F3; `jsonResponse`, `stubFetch` из F1.
- Предоставляет: `screens/MessageScreen.tsx` экспортирует `MessageScreen`; маршрут `/mail/:mailbox/:uid` отображает его; ответ, ответ всем и пересылка переходят на `/compose` с полями запроса `to`, `cc`, `subject`, `body`, `inReplyTo`.

- [ ] **Step 1: Написать падающие тесты**
Создайте `webmail-ui/src/screens/MessageScreen.test.tsx`:
```tsx
import { fireEvent, render, screen, waitFor } from '@testing-library/react'; import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest'; import { AppLayout } from '../layout/AppLayout'; import { SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http'; import { MailListScreen } from './MailListScreen'; import { MessageScreen } from './MessageScreen';
afterEach(() => { vi.unstubAllGlobals(); });
function Probe() { const location = useLocation(); return <div data-testid="location">{location.pathname + location.search}</div>; }
const detail = { uid: 12, headers: [{ name: 'Message-ID', value: '<m1@test>' }], from: 'Billing <billing@partner.example>', to: 'alice@litterkeep.test', cc: 'bob@litterkeep.test', subject: 'Invoice', date: 'Sat, 20 Dec 2026 14:05:00 +0300', text: 'Hello', html: '<p>Hello</p>', flags: ['\\Seen'], attachments: [{ section: '2', filename: 'a.pdf', mediaType: 'application/pdf', size: 1024 }] };
const mailboxes = [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 1, unseen: 0 }, { name: 'Archive', attributes: ['\\Archive'], messages: 0, unseen: 0 }];
const renderRoutes = (path: string) => render(<MemoryRouter initialEntries={[path]}><SessionProvider><Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<MailListScreen />} /><Route path="/mail/:mailbox/:uid" element={<MessageScreen />} /><Route path="/compose" element={<Probe />} /></Route></Routes></SessionProvider></MemoryRouter>);
const renderMessage = () => {
  stubFetch((url) => url === '/api/session' ? jsonResponse({ account: 'alice@litterkeep.test' }) : url === '/api/mailboxes' ? jsonResponse({ mailboxes }) : jsonResponse(detail));
  return renderRoutes('/mail/INBOX/12');
};
describe('MessageScreen', () => {
  it('renders headers and attachment links', async () => {
    renderMessage();
    expect(await screen.findByRole('heading', { name: 'Invoice' })).toBeInTheDocument(); expect(screen.getByText(/billing@partner.example/)).toBeInTheDocument(); expect(screen.getByText(/bob@litterkeep.test/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'a.pdf' })).toHaveAttribute('href', '/api/mailboxes/INBOX/messages/12/parts/2');
  });
  it('shows HTML in a sandboxed iframe without scripts', async () => {
    renderMessage(); await screen.findByRole('heading', { name: 'Invoice' }); fireEvent.click(screen.getByRole('button', { name: 'HTML' }));
    const frame = screen.getByTitle('HTML письма'); expect(frame).toHaveAttribute('sandbox', ''); expect(frame.getAttribute('sandbox')).not.toContain('allow-scripts'); expect(frame.getAttribute('sandbox')).not.toContain('allow-same-origin');
  });
  it('opens the reply form with prefilled fields', async () => {
    renderMessage(); await screen.findByRole('heading', { name: 'Invoice' }); fireEvent.click(screen.getByTitle('Ответить'));
    const probe = await screen.findByTestId('location'); const query = new URLSearchParams((probe.textContent ?? '').split('?')[1] ?? '');
    expect(query.get('to')).toBe('billing@partner.example'); expect(query.get('subject')).toBe('Re: Invoice'); expect(query.get('body')).toContain('Hello'); expect(query.get('inReplyTo')).toBe('<m1@test>');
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
```
Запуск: `npm test '--' --run src/screens/MessageScreen.test.tsx`
Ожидается: FAIL, `Failed to resolve import "./MessageScreen" from "src/screens/MessageScreen.test.tsx". Does the file exist?`.
- [ ] **Step 2: Написать экран письма**
Создайте `webmail-ui/src/screens/MessageScreen.tsx`:
```tsx
import { useCallback, useEffect, useState } from 'react'; import { Link, useNavigate, useParams } from 'react-router-dom';
import { command, request } from '../api/client'; import type { MessageDetail, MoveRequest } from '../api/types';
import { folderLabel, mailPath } from '../layout/folders'; import { useLayout } from '../layout/layout-context';
const addressOf = (value: string): string => { const match = /<([^>]+)>/.exec(value); return (match !== null && match[1] !== undefined ? match[1] : value).trim(); };
const fullDate = (raw: string): string => { const date = new Date(raw); return Number.isNaN(date.getTime()) ? raw : date.toLocaleString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' }); };
const sizeText = (size: number | null): string => size === null ? '' : size >= 1048576 ? (size / 1048576).toFixed(1) + ' МБ' : Math.max(1, Math.round(size / 1024)) + ' КБ';
function replyPath(kind: 'reply' | 'all' | 'forward', detail: MessageDetail): string {
  const params = new URLSearchParams(); const forward = kind === 'forward';
  params.set('to', forward ? '' : addressOf(detail.from));
  if (kind === 'all') params.set('cc', [detail.to, detail.cc].filter((part) => part.trim() !== '').join(', '));
  params.set('subject', (forward ? (/^fwd:/i.test(detail.subject) ? '' : 'Fwd: ') : (/^re:/i.test(detail.subject) ? '' : 'Re: ')) + detail.subject);
  if (detail.text !== null) params.set('body', '\n\n' + detail.date + ', ' + detail.from + ':\n' + detail.text);
  const messageId = detail.headers.find((header) => header.name.toLowerCase() === 'message-id');
  if (messageId !== undefined) params.set('inReplyTo', messageId.value);
  return '/compose?' + params.toString();
}
export function MessageScreen() {
  const params = useParams(); const mailbox = params.mailbox ?? 'INBOX'; const uid = params.uid ?? ''; const navigate = useNavigate(); const layout = useLayout();
  const [detail, setDetail] = useState<MessageDetail | null>(null); const [mode, setMode] = useState<'text' | 'html'>('text'); const [error, setError] = useState(''); const [pickedDestination, setPickedDestination] = useState('');
  const base = '/api/mailboxes/' + encodeURIComponent(mailbox) + '/messages/' + encodeURIComponent(uid);
  const destinations = layout.folders.filter((folder) => folder.name !== mailbox);
  const destination = pickedDestination !== '' ? pickedDestination : (destinations[0]?.name ?? '');
  const current = layout.folders.find((folder) => folder.name === mailbox);
  const load = useCallback(async () => {
    try { const data = await request<MessageDetail>('GET', base); setDetail(data); setMode(data.html !== null && data.text === null ? 'html' : 'text'); setError(''); } catch (cause) { setError(cause instanceof Error ? cause.message : 'Не удалось загрузить письмо'); }
  }, [base]);
  useEffect(() => { void load(); }, [load, layout.refreshToken]);
  const remove = async () => { try { await command('DELETE', base); layout.refresh(); navigate(mailPath(mailbox)); } catch (cause) { setError(cause instanceof Error ? cause.message : 'Не удалось удалить письмо'); } };
  const move = async () => { const body: MoveRequest = { destination }; try { await command('POST', base + '/move', body); layout.refresh(); navigate(mailPath(mailbox)); } catch (cause) { setError(cause instanceof Error ? cause.message : 'Не удалось переместить письмо'); } };
  return (
    <>
      <div className="d-flex flex-wrap align-items-center gap-2 px-3 py-2 border-bottom">
        <Link className="btn btn-sm btn-light border" to={mailPath(mailbox)}><i className="bi bi-arrow-left me-1" />Назад</Link>
        {detail !== null && <>
          <div className="btn-group btn-group-sm">
            <button type="button" className="btn btn-light border" title="Ответить" onClick={() => navigate(replyPath('reply', detail))}><i className="bi bi-reply" /></button><button type="button" className="btn btn-light border" title="Ответить всем" onClick={() => navigate(replyPath('all', detail))}><i className="bi bi-reply-all" /></button><button type="button" className="btn btn-light border" title="Переслать" onClick={() => navigate(replyPath('forward', detail))}><i className="bi bi-forward" /></button>
          </div>
          <select className="form-select form-select-sm w-auto ms-auto" aria-label="Папка назначения" value={destination} onChange={(event) => setPickedDestination(event.target.value)} disabled={destinations.length === 0}>{destinations.map((folder) => <option key={folder.name} value={folder.name}>{folderLabel(folder)}</option>)}</select>
          <button type="button" className="btn btn-sm btn-light border" title="Переместить" disabled={destination === ''} onClick={() => void move()}><i className="bi bi-folder-symlink" /></button><button type="button" className="btn btn-sm btn-light border" title="Удалить" onClick={() => void remove()}><i className="bi bi-trash" /></button>
        </>}
      </div>
      {error !== '' && <div className="alert alert-danger m-3 py-2" role="alert">{error}</div>}
      {detail !== null && (
        <div className="p-4 flex-grow-1">
          <h1 className="h5 mb-3">{detail.subject}</h1>
          <div className="d-flex align-items-start gap-3 mb-4"><span className="lk-avatar">{detail.from.slice(0, 1).toUpperCase()}</span>
            <div><div className="fw-semibold">{detail.from}</div><div className="text-body-secondary small">Кому: {detail.to}{detail.cc !== '' ? ' · Копия: ' + detail.cc : ''} · {fullDate(detail.date)}</div></div>
            <span className="badge text-bg-light border ms-auto">{current ? folderLabel(current) : mailbox}</span></div>
          {detail.text !== null && detail.html !== null && (<div className="btn-group btn-group-sm mb-3"><button type="button" className={mode === 'text' ? 'btn btn-secondary' : 'btn btn-light border'} onClick={() => setMode('text')}>Текст</button><button type="button" className={mode === 'html' ? 'btn btn-secondary' : 'btn btn-light border'} onClick={() => setMode('html')}>HTML</button></div>)}
          {mode === 'html' && detail.html !== null ? <iframe className="w-100 border rounded" style={{ minHeight: '24rem' }} title="HTML письма" sandbox="" srcDoc={detail.html} /> : <div className="lk-message-body mb-4" style={{ whiteSpace: 'pre-wrap' }}>{detail.text ?? ''}</div>}
          {detail.attachments.length > 0 && (
            <div className="card" style={{ maxWidth: '32rem' }}><div className="card-header bg-body-tertiary py-2"><i className="bi bi-paperclip me-1" />Вложения ({detail.attachments.length})</div>
              <ul className="list-group list-group-flush">{detail.attachments.map((attachment) => (
                <li key={attachment.section} className="list-group-item d-flex align-items-center gap-2"><i className="bi bi-file-earmark text-body-secondary fs-5" /><a className="text-truncate" href={base + '/parts/' + encodeURIComponent(attachment.section)}>{attachment.filename}</a><span className="text-body-secondary small ms-auto">{sizeText(attachment.size)}</span></li>
              ))}</ul></div>
          )}
        </div>
      )}
    </>
  );
}
```
- [ ] **Step 3: Подключить маршрут экрана письма**
В `webmail-ui/src/App.tsx` добавьте `import { MessageScreen } from './screens/MessageScreen';` и добавьте `<Route path="/mail/:mailbox/:uid" element={<MessageScreen />} />` после маршрута `/mail/:mailbox`.
- [ ] **Step 4: Запустить тесты и сборку**
Запуск: `npm test '--' --run` из `webmail-ui`
Ожидается: PASS, 20 тестов в 6 файлах (15 из F1-F3, 4 в `MessageScreen.test.tsx` и 1 тест маршрутизации в `App.test.tsx`).
Запуск: `npm run build` - ожидается: PASS, ошибок TypeScript нет.
- [ ] **Step 5: Сделать коммит**
```powershell
git add webmail-ui
git commit -m "feat: add webmail message view screen"
```
