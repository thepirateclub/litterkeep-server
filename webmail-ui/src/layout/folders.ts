import type { Mailbox } from '../api/types';

// Русские подписи и иконки по SPECIAL-USE атрибутам папок.
const LABELS: Record<string, string> = { '\\Inbox': 'Входящие', '\\Sent': 'Отправленные', '\\Drafts': 'Черновики', '\\Trash': 'Корзина', '\\Junk': 'Спам', '\\Archive': 'Архив' };
const ICONS: Record<string, string> = { '\\Inbox': 'bi-inbox', '\\Sent': 'bi-send', '\\Drafts': 'bi-file-earmark-text', '\\Trash': 'bi-trash', '\\Junk': 'bi-exclamation-octagon', '\\Archive': 'bi-archive' };
function pick(map: Record<string, string>, folder: Mailbox): string | undefined {
  for (const attribute of folder.attributes) { const value = map[attribute]; if (value !== undefined) return value; }
  return undefined;
}
export function folderLabel(folder: Mailbox): string { return pick(LABELS, folder) ?? folder.name; }
export function folderIcon(folder: Mailbox): string { return 'bi ' + (pick(ICONS, folder) ?? 'bi-folder2'); }
export function mailPath(folder: string): string { return '/mail/' + encodeURIComponent(folder); }
// Счётчик папки: сервер может прислать null, такой счётчик не показываем.
export function folderCount(value: number | null): number | null { return value !== null && value > 0 ? value : null; }
