import { useCallback, useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router-dom';
import { command, request } from '../api/client';
import type { MessageDetail, MoveRequest } from '../api/types';
import { folderLabel, mailPath } from '../layout/folders';
import { useLayout } from '../layout/layout-context';

const addressOf = (value: string): string => {
  const match = /<([^>]+)>/.exec(value);
  return (match !== null && match[1] !== undefined ? match[1] : value).trim();
};
const fullDate = (raw: string): string => {
  const date = new Date(raw);
  return Number.isNaN(date.getTime())
    ? raw
    : date.toLocaleString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' });
};
const sizeText = (size: number | null): string => {
  if (size === null) return '';
  return size >= 1048576 ? (size / 1048576).toFixed(1) + ' МБ' : Math.max(1, Math.round(size / 1024)) + ' КБ';
};

// Ссылка на форму ответа или пересылки с предзаполненными полями.
function replyPath(kind: 'reply' | 'all' | 'forward', detail: MessageDetail): string {
  const params = new URLSearchParams();
  const forward = kind === 'forward';
  params.set('to', forward ? '' : addressOf(detail.from));
  if (kind === 'all') params.set('cc', [detail.to, detail.cc].filter((part) => part.trim() !== '').join(', '));
  const prefix = forward ? (/^fwd:/i.test(detail.subject) ? '' : 'Fwd: ') : (/^re:/i.test(detail.subject) ? '' : 'Re: ');
  params.set('subject', prefix + detail.subject);
  if (detail.text !== null) params.set('body', '\n\n' + detail.date + ', ' + detail.from + ':\n' + detail.text);
  const messageId = detail.headers.find((header) => header.name.toLowerCase() === 'message-id');
  if (messageId !== undefined) params.set('inReplyTo', messageId.value);
  return '/compose?' + params.toString();
}

// Политика srcDoc: внешние картинки, стили и медиа не загружаются, инлайновый текст разрешён.
const CONTENT_SECURITY_POLICY = "default-src 'none'; img-src data:; style-src 'unsafe-inline'";
const CSP_META = '<meta http-equiv="Content-Security-Policy" content="' + CONTENT_SECURITY_POLICY + '">';
// Вставляет meta с политикой сразу после ведущего doctype или в самое начало документа.
// Содержимое письма не участвует в выборе позиции, поэтому комментарий или атрибут со строкой <head> не сдвигают политику.
function secureHtml(html: string): string {
  const doctype = /^\s*<!doctype[^>]*>/i.exec(html);
  const at = doctype === null ? 0 : doctype[0].length;
  return html.slice(0, at) + CSP_META + html.slice(at);
}

export function MessageScreen() {
  const params = useParams();
  const mailbox = params.mailbox ?? 'INBOX';
  const uid = params.uid ?? '';
  const navigate = useNavigate();
  const layout = useLayout();
  const [detail, setDetail] = useState<MessageDetail | null>(null);
  const [mode, setMode] = useState<'text' | 'html'>('text');
  const [error, setError] = useState('');
  const [pickedDestination, setPickedDestination] = useState('');
  const base = '/api/mailboxes/' + encodeURIComponent(mailbox) + '/messages/' + encodeURIComponent(uid);
  const destinations = layout.folders.filter((folder) => folder.name !== mailbox);
  const destination = pickedDestination !== '' ? pickedDestination : (destinations[0]?.name ?? '');
  const current = layout.folders.find((folder) => folder.name === mailbox);

  const load = useCallback(() => {
    void request<MessageDetail>('GET', base).then(
      (data) => {
        setDetail(data);
        setMode(data.html !== null && data.text === null ? 'html' : 'text');
        setError('');
      },
      (cause: unknown) => { setError(cause instanceof Error ? cause.message : 'Не удалось загрузить письмо'); },
    );
  }, [base]);

  useEffect(() => { load(); }, [load, layout.refreshToken]);

  const remove = async () => {
    try {
      await command('DELETE', base);
      layout.refresh();
      navigate(mailPath(mailbox));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Не удалось удалить письмо');
    }
  };
  const move = async () => {
    const body: MoveRequest = { destination };
    try {
      await command('POST', base + '/move', body);
      layout.refresh();
      navigate(mailPath(mailbox));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Не удалось переместить письмо');
    }
  };

  return (
    <>
      <div className="d-flex flex-wrap align-items-center gap-2 px-3 py-2 border-bottom">
        <Link className="btn btn-sm btn-light border" to={mailPath(mailbox)}><i className="bi bi-arrow-left me-1" />Назад</Link>
        {detail !== null && (
          <>
            <div className="btn-group btn-group-sm">
              <button type="button" className="btn btn-light border" title="Ответить" onClick={() => navigate(replyPath('reply', detail))}><i className="bi bi-reply" /></button>
              <button type="button" className="btn btn-light border" title="Ответить всем" onClick={() => navigate(replyPath('all', detail))}><i className="bi bi-reply-all" /></button>
              <button type="button" className="btn btn-light border" title="Переслать" onClick={() => navigate(replyPath('forward', detail))}><i className="bi bi-forward" /></button>
            </div>
            <select
              className="form-select form-select-sm w-auto ms-auto"
              aria-label="Папка назначения"
              value={destination}
              onChange={(event) => setPickedDestination(event.target.value)}
              disabled={destinations.length === 0}
            >
              {destinations.map((folder) => <option key={folder.name} value={folder.name}>{folderLabel(folder)}</option>)}
            </select>
            <button type="button" className="btn btn-sm btn-light border" title="Переместить" disabled={destination === ''} onClick={() => void move()}><i className="bi bi-folder-symlink" /></button>
            <button type="button" className="btn btn-sm btn-light border" title="Удалить" onClick={() => void remove()}><i className="bi bi-trash" /></button>
          </>
        )}
      </div>
      {error !== '' && <div className="alert alert-danger m-3 py-2" role="alert">{error}</div>}
      {detail !== null && (
        <div className="p-4 flex-grow-1">
          <h1 className="h5 mb-3">{detail.subject}</h1>
          <div className="d-flex align-items-start gap-3 mb-4">
            <span className="lk-avatar">{detail.from.slice(0, 1).toUpperCase()}</span>
            <div>
              <div className="fw-semibold">{detail.from}</div>
              <div className="text-body-secondary small">
                Кому: {detail.to}{detail.cc !== '' ? ' · Копия: ' + detail.cc : ''} · {fullDate(detail.date)}
              </div>
            </div>
            <span className="badge text-bg-light border ms-auto">{current ? folderLabel(current) : mailbox}</span>
          </div>
          {detail.text !== null && detail.html !== null && (
            <div className="btn-group btn-group-sm mb-3">
              <button type="button" className={mode === 'text' ? 'btn btn-secondary' : 'btn btn-light border'} onClick={() => setMode('text')}>Текст</button>
              <button type="button" className={mode === 'html' ? 'btn btn-secondary' : 'btn btn-light border'} onClick={() => setMode('html')}>HTML</button>
            </div>
          )}
          {mode === 'html' && detail.html !== null
            ? <iframe className="w-100 border rounded" style={{ minHeight: '24rem' }} title="HTML письма" sandbox="" srcDoc={secureHtml(detail.html)} />
            : <div className="lk-message-body mb-4" style={{ whiteSpace: 'pre-wrap' }}>{detail.text ?? ''}</div>}
          {detail.attachments.length > 0 && (
            <div className="card" style={{ maxWidth: '32rem' }}>
              <div className="card-header bg-body-tertiary py-2"><i className="bi bi-paperclip me-1" />Вложения ({detail.attachments.length})</div>
              <ul className="list-group list-group-flush">
                {detail.attachments.map((attachment) => (
                  <li key={attachment.section} className="list-group-item d-flex align-items-center gap-2">
                    <i className="bi bi-file-earmark text-body-secondary fs-5" />
                    <a className="text-truncate" href={base + '/parts/' + encodeURIComponent(attachment.section)}>{attachment.filename}</a>
                    <span className="text-body-secondary small ms-auto">{sizeText(attachment.size)}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}
    </>
  );
}
