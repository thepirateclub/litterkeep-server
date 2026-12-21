# Задача F5: Создание письма и черновики

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): там собраны общие ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail-ui/src/screens/ComposeScreen.tsx`, `webmail-ui/src/screens/ComposeScreen.test.tsx`
- Изменить: `webmail-ui/src/App.tsx`

**Интерфейсы:**
- Использует: `request`, `command`, `ApiError`, `DraftRef`, `OutgoingAttachment`, `OutgoingMessage`, `SentResult` из F1; поля запроса `to`, `cc`, `subject`, `body`, `inReplyTo` из F4.
- Предоставляет: `screens/ComposeScreen.tsx` экспортирует `ComposeScreen` и `MAX_ATTACHMENT_BYTES`; маршрут `/compose` отображает его.

- [ ] **Step 1: Написать падающие тесты**
Создайте `webmail-ui/src/screens/ComposeScreen.test.tsx`:
```tsx
import { act, fireEvent, render, screen } from '@testing-library/react'; import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest'; import { jsonResponse, stubFetch } from '../test/http'; import { ComposeScreen } from './ComposeScreen';
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });
function Probe() { const location = useLocation(); return <div data-testid="location">{location.pathname}</div>; }
const renderCompose = () => render(<MemoryRouter initialEntries={['/compose']}><Routes><Route path="/compose" element={<ComposeScreen />} /><Route path="/mail/:mailbox/:uid" element={<Probe />} /></Routes></MemoryRouter>);
describe('ComposeScreen', () => {
  it('sends a message with a base64 attachment and opens the sent copy', async () => {
    const mock = stubFetch((url, init) => url === '/api/messages' && init?.method === 'POST' ? jsonResponse({ sentUid: 5 }, 201) : new Response(null, { status: 204 }));
    renderCompose(); fireEvent.change(screen.getByLabelText('Кому'), { target: { value: 'bob@litterkeep.test' } }); fireEvent.change(screen.getByLabelText('Тема'), { target: { value: 'Plan' } });
    fireEvent.change(screen.getByLabelText('Текст'), { target: { value: 'Hello' } }); fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [new File(['hello'], 'plan.txt', { type: 'text/plain' })] } });
    await screen.findByText('plan.txt'); fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    expect(await screen.findByTestId('location')).toHaveTextContent('/mail/Sent/5');
    const call = mock.mock.calls.find(([url, init]) => String(url) === '/api/messages' && init?.method === 'POST'); expect(call).toBeDefined();
    const body: unknown = JSON.parse(String(call?.[1]?.body));
    expect(body).toMatchObject({ to: ['bob@litterkeep.test'], subject: 'Plan', text: 'Hello', attachments: [{ filename: 'plan.txt', mediaType: 'text/plain', content: 'aGVsbG8=' }] });
  });
  it('rejects attachments whose total size exceeds 25 MiB', async () => {
    const mock = stubFetch(() => new Response(null, { status: 204 })); renderCompose();
    const big = new File(['x'], 'big.bin', { type: 'application/octet-stream' }); Object.defineProperty(big, 'size', { value: 25 * 1024 * 1024 + 1 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [big] } });
    expect(await screen.findByRole('alert')).toHaveTextContent('25 МиБ'); expect(screen.queryByText('big.bin')).not.toBeInTheDocument(); expect(mock).not.toHaveBeenCalled();
  });
  it('rejects an attachment whose assembled message exceeds the limit and sends a smaller one', async () => {
    const mock = stubFetch((url, init) => url === '/api/messages' && init?.method === 'POST' ? jsonResponse({ sentUid: 6 }, 201) : new Response(null, { status: 204 })); renderCompose();
    fireEvent.change(screen.getByLabelText('Кому'), { target: { value: 'bob@litterkeep.test' } });
    const tooBig = new File(['x'], 'too-big.bin', { type: 'application/octet-stream' }); Object.defineProperty(tooBig, 'size', { value: 19_200_000 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [tooBig] } });
    expect(await screen.findByRole('alert')).toHaveTextContent('25 МиБ'); expect(screen.queryByText('too-big.bin')).not.toBeInTheDocument(); expect(mock).not.toHaveBeenCalled();
    const fits = new File(['hello'], 'fits.txt', { type: 'text/plain' }); Object.defineProperty(fits, 'size', { value: 19_000_000 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [fits] } }); await screen.findByText('fits.txt');
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    expect(await screen.findByTestId('location')).toHaveTextContent('/mail/Sent/6');
    const call = mock.mock.calls.find(([url, init]) => String(url) === '/api/messages' && init?.method === 'POST'); expect(call).toBeDefined();
  });
  it('blocks sending when the text pushes the estimated message over the limit', async () => {
    const mock = stubFetch((url, init) => url === '/api/messages' && init?.method === 'POST' ? jsonResponse({ sentUid: 7 }, 201) : new Response(null, { status: 204 })); renderCompose();
    fireEvent.change(screen.getByLabelText('Кому'), { target: { value: 'bob@litterkeep.test' } });
    const fits = new File(['hello'], 'fits.txt', { type: 'text/plain' }); Object.defineProperty(fits, 'size', { value: 19_000_000 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [fits] } }); await screen.findByText('fits.txt');
    fireEvent.change(screen.getByLabelText('Текст'), { target: { value: 'я'.repeat(34_000) } });
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('25 МиБ'); expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/messages' && init?.method === 'POST')).toBe(false);
  });
  it('autosaves a draft every 60 seconds through POST then PUT', async () => {
    vi.useFakeTimers(); const mock = stubFetch((url, init) => url === '/api/drafts' && init?.method === 'POST' ? jsonResponse({ mailbox: 'Drafts', uid: 7 }, 201) : new Response(null, { status: 204 }));
    renderCompose(); fireEvent.change(screen.getByLabelText('Тема'), { target: { value: 'Draft' } });
    await act(async () => { await vi.advanceTimersByTimeAsync(60_000); });
    expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/drafts' && init?.method === 'POST')).toBe(true);
    await act(async () => { await vi.advanceTimersByTimeAsync(60_000); });
    expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/drafts/Drafts/7' && init?.method === 'PUT')).toBe(true);
  });
});
```
Запуск: `npm test '--' --run src/screens/ComposeScreen.test.tsx`
Ожидается: FAIL, `Failed to resolve import "./ComposeScreen" from "src/screens/ComposeScreen.test.tsx". Does the file exist?`.
- [ ] **Step 2: Написать экран создания письма**
Создайте `webmail-ui/src/screens/ComposeScreen.tsx`:
```tsx
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react'; import { useNavigate, useSearchParams } from 'react-router-dom';
import { ApiError, command, request } from '../api/client'; import type { DraftRef, OutgoingAttachment, OutgoingMessage, SentResult } from '../api/types';
export const MAX_ATTACHMENT_BYTES = 25 * 1024 * 1024;
const MIME_ALLOWANCE_BYTES = 64 * 1024; const OVER_LIMIT_MESSAGE = 'Письмо с вложениями больше 25 МиБ'; const encoder = new TextEncoder();
const estimateMessageBytes = (text: string, sizes: number[]): number => { const attachments = sizes.reduce((sum, size) => { const encoded = Math.ceil(size / 3) * 4; return sum + encoded + Math.ceil(encoded / 76) * 2; }, 0); const textBytes = encoder.encode(text).length; return textBytes * 3 + Math.ceil(textBytes / 25) * 3 + MIME_ALLOWANCE_BYTES + attachments; };
const withinMessageLimit = (text: string, attachments: { size: number }[]): boolean => estimateMessageBytes(text, attachments.map((item) => item.size)) <= MAX_ATTACHMENT_BYTES;
interface AttachmentItem { file: OutgoingAttachment; size: number }
interface FormState { to: string; cc: string; bcc: string; subject: string; text: string; attachments: AttachmentItem[] }
const addresses = (value: string): string[] => value.split(/[\s,;]+/).map((part) => part.trim()).filter((part) => part.length > 0);
function readFile(file: File): Promise<OutgoingAttachment> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => { const result = reader.result; if (typeof result !== 'string') { reject(new Error('Файл не прочитан')); return; } resolve({ filename: file.name, mediaType: file.type || 'application/octet-stream', content: result.slice(result.indexOf(',') + 1) }); };
    reader.onerror = () => reject(new Error('Файл не прочитан')); reader.readAsDataURL(file);
  });
}
const payloadOf = (form: FormState, inReplyTo: string): OutgoingMessage => { const reply = inReplyTo.trim(); return { to: addresses(form.to), cc: addresses(form.cc), bcc: addresses(form.bcc), subject: form.subject, text: form.text, inReplyTo: reply === '' ? null : reply, references: reply === '' ? [] : [reply], attachments: form.attachments.map((item) => item.file) }; };
export function ComposeScreen() {
  const navigate = useNavigate(); const [searchParams] = useSearchParams(); const inReplyTo = searchParams.get('inReplyTo') ?? '';
  const [to, setTo] = useState(searchParams.get('to') ?? ''); const [cc, setCc] = useState(searchParams.get('cc') ?? ''); const [bcc, setBcc] = useState('');
  const [subject, setSubject] = useState(searchParams.get('subject') ?? ''); const [text, setText] = useState(searchParams.get('body') ?? '');
  const [attachments, setAttachments] = useState<AttachmentItem[]>([]); const [error, setError] = useState(''); const [status, setStatus] = useState(''); const [busy, setBusy] = useState(false);
  const formRef = useRef<FormState>({ to, cc, bcc, subject, text, attachments }); const draftRef = useRef<DraftRef | null>(null);
  useEffect(() => { formRef.current = { to, cc, bcc, subject, text, attachments }; }, [to, cc, bcc, subject, text, attachments]);
  const persistDraft = useCallback(async (form: FormState) => {
    try {
      setError('');
      if (!withinMessageLimit(form.text, form.attachments)) {
        setError(OVER_LIMIT_MESSAGE);
        return;
      }
      const body = payloadOf(form, inReplyTo);
      if (draftRef.current === null) draftRef.current = await request<DraftRef>('POST', '/api/drafts', body);
      else await command('PUT', '/api/drafts/' + encodeURIComponent(draftRef.current.mailbox) + '/' + draftRef.current.uid, body);
      setStatus('Черновик сохранён');
    } catch (cause) {
      setError(cause instanceof ApiError ? cause.message : 'Не удалось сохранить черновик');
    }
  }, [inReplyTo]);

  const saveDraft = useCallback(async () => {
    await persistDraft(formRef.current);
  }, [persistDraft]);
  useEffect(() => { const timer = window.setInterval(() => { void saveDraft(); }, 60_000); return () => window.clearInterval(timer); }, [saveDraft]);
  const addFiles = async (files: FileList | null) => {
    if (files === null || files.length === 0) return; setError(''); const incoming = Array.from(files);
    if (!withinMessageLimit(text, [...attachments, ...incoming])) { setError(OVER_LIMIT_MESSAGE); return; }
    try { const read = await Promise.all(incoming.map(async (file) => ({ file: await readFile(file), size: file.size }))); setAttachments((items) => [...items, ...read]); } catch { setError('Не удалось прочитать файл'); }
  };
  const send = async (event: FormEvent) => {
    event.preventDefault();
    setError('');
    const form = { to, cc, bcc, subject, text, attachments };
    if (!withinMessageLimit(form.text, form.attachments)) {
      setError(OVER_LIMIT_MESSAGE);
      return;
    }
    setBusy(true);
    try {
      navigate('/mail/Sent/' + (await request<SentResult>('POST', '/api/messages', payloadOf(form, inReplyTo))).sentUid);
    } catch (cause) {
      setError(cause instanceof ApiError ? cause.message : 'Не удалось отправить письмо');
    } finally {
      setBusy(false);
    }
  };
  const total = attachments.reduce((sum, item) => sum + item.size, 0);
  return (
    <>
      <div className="px-3 py-2 border-bottom fw-semibold">Новое письмо</div>
      <form className="p-4 flex-grow-1 d-flex flex-column gap-3" onSubmit={send}>
        <div className="d-flex align-items-center gap-2 border-bottom pb-2"><label className="text-body-secondary" style={{ width: '4.5rem' }} htmlFor="compose-to">Кому</label><input id="compose-to" type="text" className="form-control border-0 px-0" value={to} onChange={(event) => setTo(event.target.value)} required /></div>
        <div className="d-flex align-items-center gap-2 border-bottom pb-2"><label className="text-body-secondary" style={{ width: '4.5rem' }} htmlFor="compose-cc">Копия</label><input id="compose-cc" type="text" className="form-control border-0 px-0" value={cc} onChange={(event) => setCc(event.target.value)} /></div>
        <div className="d-flex align-items-center gap-2 border-bottom pb-2"><label className="text-body-secondary" style={{ width: '4.5rem' }} htmlFor="compose-bcc">Скрытая копия</label><input id="compose-bcc" type="text" className="form-control border-0 px-0" value={bcc} onChange={(event) => setBcc(event.target.value)} /></div>
        <div className="d-flex align-items-center gap-2 border-bottom pb-2"><label className="text-body-secondary" style={{ width: '4.5rem' }} htmlFor="compose-subject">Тема</label><input id="compose-subject" type="text" className="form-control border-0 px-0" value={subject} onChange={(event) => setSubject(event.target.value)} /></div>
        <textarea id="compose-text" className="form-control lk-editor p-3" aria-label="Текст" value={text} onChange={(event) => setText(event.target.value)} />
        <div className="d-flex flex-wrap align-items-center gap-2">
          <label className="btn btn-sm btn-light border mb-0" htmlFor="compose-files"><i className="bi bi-paperclip" /> Прикрепить файл</label><input id="compose-files" type="file" multiple className="visually-hidden" onChange={(event) => { void addFiles(event.target.files); event.target.value = ''; }} />
          {attachments.map((item, index) => (<span key={item.file.filename + index} className="badge rounded-pill text-bg-light border">{item.file.filename}<button type="button" className="btn-close btn-close-sm ms-1" aria-label={'Убрать ' + item.file.filename} onClick={() => setAttachments((items) => items.filter((_, position) => position !== index))} /></span>))}
          {attachments.length > 0 && <span className="text-body-secondary small">Файлов: {attachments.length}, {Math.round(total / 1024)} КБ</span>}
        </div>
        {error !== '' && <div className="alert alert-danger py-2" role="alert">{error}</div>}{status !== '' && <div className="text-body-secondary small">{status}</div>}
        <div className="d-flex align-items-center gap-2"><button type="submit" className="btn btn-primary" disabled={busy}><i className="bi bi-send me-1" />Отправить</button><button type="button" className="btn btn-light border" onClick={() => void persistDraft({ to, cc, bcc, subject, text, attachments })}>Сохранить черновик</button></div>
      </form>
    </>
  );
}
```
- [ ] **Step 3: Подключить маршрут экрана создания письма**
В `webmail-ui/src/App.tsx` добавьте `import { ComposeScreen } from './screens/ComposeScreen';` и добавьте `<Route path="/compose" element={<ComposeScreen />} />` во вложенные маршруты `AppLayout`.
- [ ] **Step 4: Запустить тесты и сборку**
Запуск: `npm test '--' --run` из `webmail-ui`
Ожидается: PASS, 27 тестов в 7 файлах (5 в `ComposeScreen.test.tsx`, 5 в `client.test.ts`).
Запуск: `npm run build` - ожидается: PASS, ошибок TypeScript нет.
- [ ] **Step 5: Сделать коммит**
```powershell
git add webmail-ui
git commit -m "feat: add webmail compose screen"
```
