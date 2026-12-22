import { useCallback, useEffect, useMemo, useState, type FormEvent } from 'react';
import { Link, useParams, useSearchParams } from 'react-router-dom';
import { command, request } from '../api/client';
import type { MessageList, MoveRequest } from '../api/types';
import { folderLabel, mailPath } from '../layout/folders';
import { useLayout } from '../layout/layout-context';

const listDate = (raw: string): string => {
  const date = new Date(raw);
  if (Number.isNaN(date.getTime())) return raw;
  return date.toDateString() === new Date().toDateString()
    ? date.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' })
    : date.toLocaleDateString('ru-RU', { day: '2-digit', month: '2-digit' });
};

export function MailListScreen() {
  const mailbox = useParams().mailbox ?? 'INBOX';
  const layout = useLayout();
  const [searchParams, setSearchParams] = useSearchParams();
  const page = Math.max(1, Number(searchParams.get('page') ?? '1') || 1);
  const query = searchParams.get('query') ?? '';
  const [searchDraft, setSearchDraft] = useState<{ query: string; value: string } | null>(null);
  const search = searchDraft !== null && searchDraft.query === query ? searchDraft.value : query;
  const [data, setData] = useState<MessageList | null>(null);
  const [error, setError] = useState('');
  const [pickedDestination, setPickedDestination] = useState('');
  const destinations = useMemo(() => layout.folders.filter((folder) => folder.name !== mailbox), [layout.folders, mailbox]);
  const destination = pickedDestination !== '' ? pickedDestination : (destinations[0]?.name ?? '');
  const currentFolder = layout.folders.find((folder) => folder.name === mailbox);
  const unseen = currentFolder?.unseen;
  const base = '/api/mailboxes/' + encodeURIComponent(mailbox) + '/messages';
  const selectionKey = base + '|' + page + '|' + query + '|' + layout.refreshToken;
  const [selection, setSelection] = useState<{ key: string; uids: number[] }>({ key: selectionKey, uids: [] });
  const selected = selection.key === selectionKey ? selection.uids : [];

  const load = useCallback(() => {
    void request<MessageList>('GET', base + '?page=' + page + '&query=' + encodeURIComponent(query)).then(
      (list) => { setData(list); setError(''); },
      (cause: unknown) => { setError(cause instanceof Error ? cause.message : 'Не удалось загрузить список'); },
    );
  }, [base, page, query]);

  useEffect(() => { load(); }, [load, layout.refreshToken]);
  useEffect(() => {
    const timer = window.setInterval(() => { load(); }, 60_000);
    return () => window.clearInterval(timer);
  }, [load]);

  const size = data === null || data.pageSize <= 0 ? 50 : data.pageSize;
  const pageCount = data === null ? 1 : Math.max(1, Math.ceil(data.total / size));
  const first = data === null || data.total === 0 ? 0 : (page - 1) * size + 1;
  const last = data === null ? 0 : Math.min(page * size, data.total);
  const go = (next: number) => {
    const params = new URLSearchParams(searchParams);
    params.set('page', String(next));
    setSearchParams(params);
  };
  const find = (event: FormEvent) => {
    event.preventDefault();
    const params = new URLSearchParams();
    if (search.trim() !== '') params.set('query', search.trim());
    params.set('page', '1');
    setSearchDraft(null);
    setSearchParams(params);
  };
  const toggle = (uid: number) => setSelection((current) => {
    const items = current.key === selectionKey ? current.uids : [];
    return { key: selectionKey, uids: items.includes(uid) ? items.filter((item) => item !== uid) : [...items, uid] };
  });
  const toggleAll = () => {
    const uids = data === null ? [] : data.messages.map((item) => item.uid);
    setSelection({ key: selectionKey, uids: selected.length === uids.length ? [] : uids });
  };
  const forSelected = async (action: (uid: number) => Promise<void>) => {
    if (selected.length === 0) return;
    try {
      setError('');
      for (const uid of selected) await action(uid);
      setSelection({ key: selectionKey, uids: [] });
      layout.refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Не удалось выполнить действие');
    }
  };
  const flags = (flag: string) => forSelected((uid) => command('POST', base + '/' + uid + '/flags', { add: [flag], remove: [] }));
  const remove = () => forSelected((uid) => command('DELETE', base + '/' + uid));
  const move = () => {
    const body: MoveRequest = { destination };
    void forSelected((uid) => command('POST', base + '/' + uid + '/move', body));
  };

  return (
    <>
      <div className="d-flex flex-wrap align-items-center gap-2 px-3 py-2 border-bottom">
        <input
          type="checkbox"
          className="form-check-input"
          aria-label="Выбрать все"
          checked={data !== null && data.messages.length > 0 && selected.length === data.messages.length}
          onChange={toggleAll}
        />
        <div className="btn-group btn-group-sm">
          <button type="button" className="btn btn-light border" title="Обновить" onClick={() => layout.refresh()}><i className="bi bi-arrow-clockwise" /></button>
          <button type="button" className="btn btn-light border" title="Отметить прочитанным" disabled={selected.length === 0} onClick={() => void flags('\\Seen')}><i className="bi bi-envelope-open" /></button>
          <button type="button" className="btn btn-light border" title="Отметить флагом" disabled={selected.length === 0} onClick={() => void flags('\\Flagged')}><i className="bi bi-flag" /></button>
          <button type="button" className="btn btn-light border" title="Удалить" disabled={selected.length === 0} onClick={() => void remove()}><i className="bi bi-trash" /></button>
        </div>
        <select
          className="form-select form-select-sm w-auto"
          aria-label="Папка назначения"
          value={destination}
          onChange={(event) => setPickedDestination(event.target.value)}
          disabled={destinations.length === 0}
        >
          {destinations.map((folder) => <option key={folder.name} value={folder.name}>{folderLabel(folder)}</option>)}
        </select>
        <button type="button" className="btn btn-sm btn-light border" title="Переместить" disabled={selected.length === 0 || destination === ''} onClick={move}><i className="bi bi-folder-symlink" /></button>
        <form className="lk-search" onSubmit={find}>
          <input
            type="search"
            className="form-control form-control-sm"
            aria-label="Поиск писем"
            placeholder="Поиск писем: тема, отправитель, текст"
            value={search}
            onChange={(event) => setSearchDraft({ query, value: event.target.value })}
          />
        </form>
        <span className="text-body-secondary small">{first}-{last} из {data?.total ?? 0}</span>
        <div className="ms-auto btn-group btn-group-sm">
          <button type="button" className="btn btn-light border" aria-label="Предыдущая страница" disabled={page <= 1} onClick={() => go(page - 1)}><i className="bi bi-chevron-left" /></button>
          <button type="button" className="btn btn-light border" aria-label="Следующая страница" disabled={page >= pageCount} onClick={() => go(page + 1)}><i className="bi bi-chevron-right" /></button>
        </div>
      </div>
      {error !== '' && <div className="alert alert-danger m-3 py-2" role="alert">{error}</div>}
      <div className="table-responsive flex-grow-1">
        <table className="table table-hover align-middle mb-0 lk-list-table">
          <tbody>
            {data !== null && data.messages.length === 0 && (
              <tr><td colSpan={6} className="text-center text-body-secondary py-5">Писем нет</td></tr>
            )}
            {data !== null && data.messages.map((message) => {
              const unread = !message.flags.includes('\\Seen');
              return (
                <tr key={message.uid} className="lk-row">
                  <td className="ps-3 lk-cell-check" style={{ width: '2.25rem' }}>
                    <input
                      type="checkbox"
                      className="form-check-input"
                      aria-label={'Выбрать письмо ' + message.subject}
                      checked={selected.includes(message.uid)}
                      onChange={() => toggle(message.uid)}
                    />
                  </td>
                  <td className="lk-cell-star" style={{ width: '2rem' }}>
                    <i className={'bi ' + (message.flags.includes('\\Flagged') ? 'bi-star-fill text-warning' : 'bi-star text-body-secondary')} />
                  </td>
                  <td className={'lk-truncate lk-cell-from' + (unread ? ' lk-unread' : '')} style={{ maxWidth: '12rem' }}>{message.from}</td>
                  <td className="lk-subject-cell">
                    <div className={'lk-truncate' + (unread ? ' lk-unread' : '')}>
                      <Link className="text-body text-decoration-none" to={mailPath(mailbox) + '/' + message.uid}>{message.subject}</Link>
                    </div>
                  </td>
                  <td className="text-center lk-cell-attach" style={{ width: '2.5rem' }}>
                    {message.hasAttachment && <i className="bi bi-paperclip text-body-secondary" />}
                  </td>
                  <td className="text-end pe-3 text-body-secondary small lk-cell-date" style={{ width: '5.5rem' }}>{listDate(message.date)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <div className="border-top px-3 py-2 text-body-secondary small">
        Папка «{currentFolder ? folderLabel(currentFolder) : mailbox}», {data?.total ?? 0} писем{typeof unseen === 'number' ? ', ' + unseen + ' непрочитанных' : ''}
      </div>
    </>
  );
}
