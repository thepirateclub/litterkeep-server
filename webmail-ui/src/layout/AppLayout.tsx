import { useCallback, useEffect, useMemo, useState } from 'react';
import { Link, NavLink, Outlet, useNavigate, useOutletContext, useParams } from 'react-router-dom';
import { request } from '../api/client';
import type { Mailbox, MailboxList } from '../api/types';
import { useSession } from '../state/session';

export interface LayoutContextValue { folders: Mailbox[]; refreshToken: number; refresh: () => void }
export function useLayout(): LayoutContextValue { return useOutletContext<LayoutContextValue>(); }
// Русские подписи и иконки по SPECIAL-USE атрибутам папок.
const LABELS: Record<string, string> = { '\\Inbox': 'Входящие', '\\Sent': 'Отправленные', '\\Drafts': 'Черновики', '\\Trash': 'Корзина', '\\Junk': 'Спам', '\\Archive': 'Архив' };
const ICONS: Record<string, string> = { '\\Inbox': 'bi-inbox', '\\Sent': 'bi-send', '\\Drafts': 'bi-file-earmark-text', '\\Trash': 'bi-trash', '\\Junk': 'bi-exclamation-octagon', '\\Archive': 'bi-archive' };
function pick(map: Record<string, string>, folder: Mailbox): string | undefined {
  for (const attribute of folder.attributes) { const value = map[attribute]; if (value !== undefined) return value; }
  return undefined;
}
// Счётчик папки: сервер может прислать null, такой счётчик не показываем.
function folderCount(value: number | null): number | null { return value !== null && value > 0 ? value : null; }
export function folderLabel(folder: Mailbox): string { return pick(LABELS, folder) ?? folder.name; }
export function mailPath(folder: string): string { return '/mail/' + encodeURIComponent(folder); }

export function AppLayout() {
  const [folders, setFolders] = useState<Mailbox[]>([]);
  const [refreshToken, setRefreshToken] = useState(0);
  const params = useParams();
  const navigate = useNavigate();
  const { account, logout } = useSession();
  const load = useCallback(async () => {
    try { setFolders((await request<MailboxList>('GET', '/api/mailboxes')).mailboxes); } catch { setFolders([]); }
  }, []);
  useEffect(() => { void load(); }, [load]);
  const refresh = useCallback(() => { setRefreshToken((value) => value + 1); void load(); }, [load]);
  const context = useMemo(() => ({ folders, refreshToken, refresh }), [folders, refreshToken, refresh]);
  const current = params.mailbox ?? '';
  return (
    <>
      <header className="lk-topbar border-bottom bg-body d-flex align-items-center gap-3 px-3">
        <Link className="d-flex align-items-center gap-2 text-decoration-none text-body" to={mailPath('INBOX')}>
          <span className="lk-avatar" style={{ backgroundColor: '#1f6feb', color: '#fff' }}><i className="bi bi-envelope-paper-fill" /></span>
          <span className="fw-semibold">Litterkeep Web</span>
        </Link>
        <div className="ms-auto d-flex align-items-center gap-2">
          <button type="button" className="btn btn-sm btn-light border" title="Обновить" onClick={refresh}><i className="bi bi-arrow-clockwise" /></button>
          <span className="lk-avatar">{(account ?? '').slice(0, 1).toUpperCase()}</span>
          <span className="small text-body-secondary d-none d-md-inline">{account ?? ''}</span>
          <button type="button" className="btn btn-sm btn-light border" title="Выйти" onClick={() => { void logout().catch(() => undefined); navigate('/login', { replace: true }); }}><i className="bi bi-box-arrow-right" /></button>
        </div>
      </header>
      <div className="lk-mobile-folders border-bottom px-3 py-2 bg-body-tertiary">
        <select className="form-select form-select-sm" aria-label="Папка" value={current} onChange={(event) => navigate(mailPath(event.target.value))}>
          {folders.map((folder) => { const count = folderCount(folder.messages); return <option key={folder.name} value={folder.name}>{folderLabel(folder)}{count !== null ? ' (' + count + ')' : ''}</option>; })}
        </select>
      </div>
      <div className="lk-layout">
        <nav className="lk-sidebar p-3">
          <Link className="btn btn-primary w-100 mb-3" to="/compose"><i className="bi bi-pencil-square me-2" />Написать</Link>
          <div className="text-uppercase small text-body-secondary fw-semibold mb-1">Почта</div>
          {folders.map((folder) => {
            const count = folderCount(folder.messages);
            return (
              <Link key={folder.name} className={'lk-folder-link' + (current === folder.name ? ' active' : '')} to={mailPath(folder.name)}>
                <i className={'bi ' + (pick(ICONS, folder) ?? 'bi-folder2')} />{folderLabel(folder)}{count !== null && <span className="lk-folder-count">{count}</span>}
              </Link>
            );
          })}
          <div className="text-uppercase small text-body-secondary fw-semibold mt-4 mb-1">Настройки</div>
          <NavLink className={({ isActive }) => 'lk-folder-link' + (isActive ? ' active' : '')} to="/filters"><i className="bi bi-funnel" />Фильтры</NavLink>
        </nav>
        <main className="lk-main d-flex flex-column"><Outlet context={context} /></main>
      </div>
    </>
  );
}
