import { useOutletContext } from 'react-router-dom';
import type { Mailbox } from '../api/types';

export interface LayoutContextValue { folders: Mailbox[]; refreshToken: number; refresh: () => void }
export function useLayout(): LayoutContextValue { return useOutletContext<LayoutContextValue>(); }
