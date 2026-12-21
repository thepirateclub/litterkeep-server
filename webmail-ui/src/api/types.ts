// DTO JSON API: имена полей совпадают с разделом JSON shapes в README плана.
export interface Account { account: string }
export interface SessionRequest { account: string; password: string }
export interface Mailbox { name: string; attributes: string[]; messages: number | null; unseen: number | null }
export interface MailboxList { mailboxes: Mailbox[] }
export interface MessageSummary { uid: number; from: string; to: string; subject: string; date: string; flags: string[]; hasAttachment: boolean }
export interface MessageList { mailbox: string; page: number; pageSize: number; total: number; messages: MessageSummary[] }
export interface HeaderEntry { name: string; value: string }
export interface Attachment { section: string; filename: string; mediaType: string; size: number | null }
export interface MessageDetail { uid: number; headers: HeaderEntry[]; from: string; to: string; cc: string; subject: string; date: string; text: string | null; html: string | null; flags: string[]; attachments: Attachment[] }
export interface FlagChange { add: string[]; remove: string[] }
export interface MoveRequest { destination: string }
export interface OutgoingAttachment { filename: string; mediaType: string; content: string }
export interface OutgoingMessage { to: string[]; cc: string[]; bcc: string[]; subject: string; text: string; inReplyTo: string | null; references: string[]; attachments: OutgoingAttachment[] }
export interface SentResult { sentUid: number }
export interface DraftRef { mailbox: string; uid: number }
export interface Script { name: string; active: boolean }
export interface ActiveScript { name: string; source: string }
export interface FiltersResponse { scripts: Script[]; active: ActiveScript | null }
