# Задача F3: Почтовые ящики и список писем

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): там собраны общие ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail-ui/src/screens/MailListScreen.tsx`, `webmail-ui/src/screens/MailListScreen.test.tsx`
- Изменить: `webmail-ui/src/App.tsx`

**Интерфейсы:**
- Использует: `request`, `command`, `MessageList`, `MoveRequest` из F1; `AppLayout`, `useLayout`, `folderLabel`, `mailPath` из F1; `SessionProvider` из F2; `jsonResponse`, `stubFetch` из F1.
- Предоставляет: `screens/MailListScreen.tsx` экспортирует `MailListScreen`; маршрут `/mail/:mailbox` отображает его внутри `AppLayout`.

- [ ] **Step 1: Написать падающие тесты**
Создайте `webmail-ui/src/screens/MailListScreen.test.tsx`:
```tsx
import { fireEvent, render, screen, waitFor } from '@testing-library/react'; import { MemoryRouter, Route, Routes, useNavigate } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest'; import { AppLayout } from '../layout/AppLayout'; import { SessionProvider } from '../state/session';
import { jsonResponse, stubFetch } from '../test/http'; import { MailListScreen } from './MailListScreen';
afterEach(() => { vi.unstubAllGlobals(); });
const mailboxes = [{ name: 'INBOX', attributes: ['\\Inbox'], messages: 2, unseen: 1 }, { name: 'Archive', attributes: ['\\Archive'], messages: 0, unseen: 0 }];
const row = (uid: number, subject: string) => ({ uid, from: 'peer@litterkeep.test', to: 'alice@litterkeep.test', subject, date: 'Sat, 20 Dec 2026 14:05:00 +0300', flags: ['\\Seen'], hasAttachment: false });
const list = (page: number, total: number, messages: unknown[]) => jsonResponse({ mailbox: 'INBOX', page, pageSize: 50, total, messages });
const api = (messages: (url: string) => Response) => (url: string, init?: RequestInit) => {
  if (url === '/api/session') return jsonResponse({ account: 'alice@litterkeep.test' });
  if (url === '/api/mailboxes') return jsonResponse({ mailboxes });
  if (init?.method === 'DELETE') return new Response(null, { status: 204 });
  return url.startsWith('/api/mailboxes/INBOX/messages?') ? messages(url) : jsonResponse({ error: { code: 'not_found', message: 'not found' } }, 404);
};
function BackButton() { const navigate = useNavigate(); return <button type="button" onClick={() => navigate(-1)}>Назад</button>; }
const renderList = () => render(<MemoryRouter initialEntries={['/mail/INBOX']}><SessionProvider><Routes><Route element={<AppLayout />}><Route path="/mail/:mailbox" element={<MailListScreen />} /><Route path="/mail/:mailbox/:uid" element={<div>message</div>} /></Route></Routes></SessionProvider><BackButton /></MemoryRouter>);
describe('MailListScreen', () => {
  it('renders a message row with a link to the message', async () => {
    stubFetch(api(() => list(1, 1, [row(12, 'Invoice')]))); renderList();
    expect(await screen.findByRole('link', { name: 'Invoice' })).toHaveAttribute('href', '/mail/INBOX/12'); expect(screen.getByText('peer@litterkeep.test')).toBeInTheDocument();
  });
  it('shows the empty state', async () => {
    stubFetch(api(() => list(1, 0, []))); renderList(); expect(await screen.findByText('Писем нет')).toBeInTheDocument();
  });
  it('switches to the next page', async () => {
    const mock = stubFetch(api((url) => url.includes('page=2') ? list(2, 120, [row(60, 'Second')]) : list(1, 120, [row(70, 'First')])));
    renderList(); await screen.findByRole('link', { name: 'First' }); fireEvent.click(screen.getByRole('button', { name: 'Следующая страница' }));
    expect(await screen.findByRole('link', { name: 'Second' })).toBeInTheDocument(); expect(mock.mock.calls.some(([url]) => String(url).includes('messages?page=2&query='))).toBe(true);
  });
  it('sends DELETE for the selected message and reloads the list', async () => {
    let loads = 0; const mock = stubFetch(api(() => { loads += 1; return list(1, 1, [row(12, 'Invoice')]); }));
    renderList(); await screen.findByRole('link', { name: 'Invoice' });
    fireEvent.click(screen.getByRole('checkbox', { name: 'Выбрать письмо Invoice' })); fireEvent.click(screen.getByTitle('Удалить'));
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
```
Запуск: `npm test '--' --run src/screens/MailListScreen.test.tsx` из `webmail-ui`
Ожидается: FAIL, `Failed to resolve import "./MailListScreen" from "src/screens/MailListScreen.test.tsx". Does the file exist?`.
- [ ] **Step 2: Написать экран списка писем**
Создайте `webmail-ui/src/screens/MailListScreen.tsx`:
```tsx
import { useCallback, useEffect, useMemo, useState, type FormEvent } from 'react'; import { Link, useParams, useSearchParams } from 'react-router-dom';
import { command, request } from '../api/client'; import type { MessageList, MoveRequest } from '../api/types';
import { folderLabel, mailPath } from '../layout/folders'; import { useLayout } from '../layout/layout-context';
const listDate = (raw: string): string => { const date = new Date(raw); if (Number.isNaN(date.getTime())) return raw; return date.toDateString() === new Date().toDateString() ? date.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' }) : date.toLocaleDateString('ru-RU', { day: '2-digit', month: '2-digit' }); };
export function MailListScreen() {
  const mailbox = useParams().mailbox ?? 'INBOX'; const layout = useLayout(); const [searchParams, setSearchParams] = useSearchParams();
  const page = Math.max(1, Number(searchParams.get('page') ?? '1') || 1); const query = searchParams.get('query') ?? '';
  const [searchDraft, setSearchDraft] = useState<{ query: string; value: string } | null>(null);
  const search = searchDraft !== null && searchDraft.query === query ? searchDraft.value : query;
  const [data, setData] = useState<MessageList | null>(null); const [error, setError] = useState('');
  const [pickedDestination, setPickedDestination] = useState('');
  const destinations = useMemo(() => layout.folders.filter((folder) => folder.name !== mailbox), [layout.folders, mailbox]);
  const destination = pickedDestination !== '' ? pickedDestination : (destinations[0]?.name ?? '');
  const currentFolder = layout.folders.find((folder) => folder.name === mailbox);
  const unseen = currentFolder?.unseen;
  const base = '/api/mailboxes/' + encodeURIComponent(mailbox) + '/messages';
  const selectionKey = base + '|' + page + '|' + query + '|' + layout.refreshToken;
  const [selection, setSelection] = useState<{ key: string; uids: number[] }>({ key: selectionKey, uids: [] });
  const selected = selection.key === selectionKey ? selection.uids : [];
  const load = useCallback(async () => {
    try { setData(await request<MessageList>('GET', base + '?page=' + page + '&query=' + encodeURIComponent(query))); setError(''); } catch (cause) { setError(cause instanceof Error ? cause.message : 'Не удалось загрузить список'); }
  }, [base, page, query]);
  useEffect(() => { void load(); }, [load, layout.refreshToken]);
  useEffect(() => { const timer = window.setInterval(() => { void load(); }, 60_000); return () => window.clearInterval(timer); }, [load]);
  const size = data === null || data.pageSize <= 0 ? 50 : data.pageSize; const pageCount = data === null ? 1 : Math.max(1, Math.ceil(data.total / size));
  const first = data === null || data.total === 0 ? 0 : (page - 1) * size + 1; const last = data === null ? 0 : Math.min(page * size, data.total);
  const go = (next: number) => { const params = new URLSearchParams(searchParams); params.set('page', String(next)); setSearchParams(params); };
  const find = (event: FormEvent) => { event.preventDefault(); const params = new URLSearchParams(); if (search.trim() !== '') params.set('query', search.trim()); params.set('page', '1'); setSearchDraft(null); setSearchParams(params); };
  const toggle = (uid: number) => setSelection((current) => {
    const items = current.key === selectionKey ? current.uids : [];
    return { key: selectionKey, uids: items.includes(uid) ? items.filter((item) => item !== uid) : [...items, uid] };
  });
  const toggleAll = () => { const uids = data === null ? [] : data.messages.map((item) => item.uid); setSelection({ key: selectionKey, uids: selected.length === uids.length ? [] : uids }); };
  const forSelected = async (action: (uid: number) => Promise<void>) => {
    if (selected.length === 0) return;
    try { setError(''); for (const uid of selected) await action(uid); setSelection({ key: selectionKey, uids: [] }); layout.refresh(); } catch (cause) { setError(cause instanceof Error ? cause.message : 'Не удалось выполнить действие'); }
  };
  const flags = (flag: string) => forSelected((uid) => command('POST', base + '/' + uid + '/flags', { add: [flag], remove: [] }));
  const remove = () => forSelected((uid) => command('DELETE', base + '/' + uid));
  const move = () => { const body: MoveRequest = { destination }; void forSelected((uid) => command('POST', base + '/' + uid + '/move', body)); };
  return (
    <>
      <div className="d-flex flex-wrap align-items-center gap-2 px-3 py-2 border-bottom">
        <input type="checkbox" className="form-check-input" aria-label="Выбрать все" checked={data !== null && data.messages.length > 0 && selected.length === data.messages.length} onChange={toggleAll} />
        <div className="btn-group btn-group-sm">
          <button type="button" className="btn btn-light border" title="Обновить" onClick={() => layout.refresh()}><i className="bi bi-arrow-clockwise" /></button><button type="button" className="btn btn-light border" title="Отметить прочитанным" disabled={selected.length === 0} onClick={() => void flags('\\Seen')}><i className="bi bi-envelope-open" /></button>
          <button type="button" className="btn btn-light border" title="Отметить флагом" disabled={selected.length === 0} onClick={() => void flags('\\Flagged')}><i className="bi bi-flag" /></button><button type="button" className="btn btn-light border" title="Удалить" disabled={selected.length === 0} onClick={() => void remove()}><i className="bi bi-trash" /></button>
        </div>
        <select className="form-select form-select-sm w-auto" aria-label="Папка назначения" value={destination} onChange={(event) => setPickedDestination(event.target.value)} disabled={destinations.length === 0}>{destinations.map((folder) => <option key={folder.name} value={folder.name}>{folderLabel(folder)}</option>)}</select>
        <button type="button" className="btn btn-sm btn-light border" title="Переместить" disabled={selected.length === 0 || destination === ''} onClick={move}><i className="bi bi-folder-symlink" /></button>
        <form className="lk-search" onSubmit={find}><input type="search" className="form-control form-control-sm" aria-label="Поиск писем" placeholder="Поиск писем: тема, отправитель, текст" value={search} onChange={(event) => setSearchDraft({ query, value: event.target.value })} /></form>
        <span className="text-body-secondary small">{first}-{last} из {data?.total ?? 0}</span>
        <div className="ms-auto btn-group btn-group-sm">
          <button type="button" className="btn btn-light border" aria-label="Предыдущая страница" disabled={page <= 1} onClick={() => go(page - 1)}><i className="bi bi-chevron-left" /></button><button type="button" className="btn btn-light border" aria-label="Следующая страница" disabled={page >= pageCount} onClick={() => go(page + 1)}><i className="bi bi-chevron-right" /></button>
        </div>
      </div>
      {error !== '' && <div className="alert alert-danger m-3 py-2" role="alert">{error}</div>}
      <div className="table-responsive flex-grow-1"><table className="table table-hover align-middle mb-0 lk-list-table"><tbody>
        {data !== null && data.messages.length === 0 && <tr><td colSpan={6} className="text-center text-body-secondary py-5">Писем нет</td></tr>}
        {data !== null && data.messages.map((message) => {
          const unread = !message.flags.includes('\\Seen');
          return (
            <tr key={message.uid} className="lk-row">
              <td className="ps-3 lk-cell-check" style={{ width: '2.25rem' }}><input type="checkbox" className="form-check-input" aria-label={'Выбрать письмо ' + message.subject} checked={selected.includes(message.uid)} onChange={() => toggle(message.uid)} /></td><td className="lk-cell-star" style={{ width: '2rem' }}><i className={'bi ' + (message.flags.includes('\\Flagged') ? 'bi-star-fill text-warning' : 'bi-star text-body-secondary')} /></td>
              <td className={'lk-truncate lk-cell-from' + (unread ? ' lk-unread' : '')} style={{ maxWidth: '12rem' }}>{message.from}</td><td className="lk-subject-cell"><div className={'lk-truncate' + (unread ? ' lk-unread' : '')}><Link className="text-body text-decoration-none" to={mailPath(mailbox) + '/' + message.uid}>{message.subject}</Link></div></td>
              <td className="text-center lk-cell-attach" style={{ width: '2.5rem' }}>{message.hasAttachment && <i className="bi bi-paperclip text-body-secondary" />}</td><td className="text-end pe-3 text-body-secondary small lk-cell-date" style={{ width: '5.5rem' }}>{listDate(message.date)}</td>
            </tr>
          );
        })}
      </tbody></table></div>
      <div className="border-top px-3 py-2 text-body-secondary small">Папка «{currentFolder ? folderLabel(currentFolder) : mailbox}», {data?.total ?? 0} писем{typeof unseen === 'number' ? ', ' + unseen + ' непрочитанных' : ''}</div>
    </>
  );
}
```
- [ ] **Step 3: Подключить маршрут экрана списка**
В `webmail-ui/src/App.tsx` добавьте `import { MailListScreen } from './screens/MailListScreen';` и замените защищённые маршруты на:
```tsx
<Route element={<ProtectedRoute />}>
  <Route element={<AppLayout />}>
    <Route path="/" element={<Navigate to="/mail/INBOX" replace />} />
    <Route path="/mail/:mailbox" element={<MailListScreen />} />
  </Route>
</Route>
```
- [ ] **Step 4: Запустить тесты и сборку**
Запуск: `npm test '--' --run` из `webmail-ui`
Ожидается: PASS, 20 тестов в 6 файлах (9 из F1 и F2, 5 в `MailListScreen.test.tsx`, 1 тест нулевых счётчиков в `AppLayout.test.tsx`, 4 в `MessageScreen.test.tsx` и 1 тест маршрутизации в `App.test.tsx`).
Запуск: `npm run build` - ожидается: PASS, ошибок TypeScript нет.
- [ ] **Step 5: Сделать коммит**
```powershell
git add webmail-ui
git commit -m "feat: add webmail message list"
```
