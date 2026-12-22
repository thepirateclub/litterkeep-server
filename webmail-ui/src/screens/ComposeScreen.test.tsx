import { act, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { jsonResponse, stubFetch } from '../test/http';
import { ComposeScreen } from './ComposeScreen';

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

function Probe() {
  const location = useLocation();
  return <div data-testid="location">{location.pathname}</div>;
}

const renderCompose = () => render(
  <MemoryRouter initialEntries={['/compose']}>
    <Routes>
      <Route path="/compose" element={<ComposeScreen />} />
      <Route path="/mail/:mailbox/:uid" element={<Probe />} />
    </Routes>
  </MemoryRouter>,
);

describe('ComposeScreen', () => {
  it('sends a message with a base64 attachment and opens the sent copy', async () => {
    const mock = stubFetch((url, init) => (url === '/api/messages' && init?.method === 'POST'
      ? jsonResponse({ sentUid: 5 }, 201)
      : new Response(null, { status: 204 })));
    renderCompose();
    fireEvent.change(screen.getByLabelText('Кому'), { target: { value: 'bob@litterkeep.test' } });
    fireEvent.change(screen.getByLabelText('Тема'), { target: { value: 'Plan' } });
    fireEvent.change(screen.getByLabelText('Текст'), { target: { value: 'Hello' } });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [new File(['hello'], 'plan.txt', { type: 'text/plain' })] } });
    await screen.findByText('plan.txt');
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    expect(await screen.findByTestId('location')).toHaveTextContent('/mail/Sent/5');
    const call = mock.mock.calls.find(([url, init]) => String(url) === '/api/messages' && init?.method === 'POST');
    expect(call).toBeDefined();
    const body: unknown = JSON.parse(String(call?.[1]?.body));
    expect(body).toMatchObject({ to: ['bob@litterkeep.test'], subject: 'Plan', text: 'Hello', attachments: [{ filename: 'plan.txt', mediaType: 'text/plain', content: 'aGVsbG8=' }] });
  });

  it('rejects attachments whose total size exceeds 25 MiB', async () => {
    const mock = stubFetch(() => new Response(null, { status: 204 }));
    renderCompose();
    const big = new File(['x'], 'big.bin', { type: 'application/octet-stream' });
    Object.defineProperty(big, 'size', { value: 25 * 1024 * 1024 + 1 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [big] } });
    expect(await screen.findByRole('alert')).toHaveTextContent('25 МиБ');
    expect(screen.queryByText('big.bin')).not.toBeInTheDocument();
    expect(mock).not.toHaveBeenCalled();
  });

  it('rejects an attachment whose assembled message exceeds the limit and sends a smaller one', async () => {
    const mock = stubFetch((url, init) => (url === '/api/messages' && init?.method === 'POST'
      ? jsonResponse({ sentUid: 6 }, 201)
      : new Response(null, { status: 204 })));
    renderCompose();
    fireEvent.change(screen.getByLabelText('Кому'), { target: { value: 'bob@litterkeep.test' } });
    const tooBig = new File(['x'], 'too-big.bin', { type: 'application/octet-stream' });
    Object.defineProperty(tooBig, 'size', { value: 19_200_000 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [tooBig] } });
    expect(await screen.findByRole('alert')).toHaveTextContent('25 МиБ');
    expect(screen.queryByText('too-big.bin')).not.toBeInTheDocument();
    expect(mock).not.toHaveBeenCalled();
    const fits = new File(['hello'], 'fits.txt', { type: 'text/plain' });
    Object.defineProperty(fits, 'size', { value: 19_000_000 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [fits] } });
    await screen.findByText('fits.txt');
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    expect(await screen.findByTestId('location')).toHaveTextContent('/mail/Sent/6');
    const call = mock.mock.calls.find(([url, init]) => String(url) === '/api/messages' && init?.method === 'POST');
    expect(call).toBeDefined();
  });

  it('blocks sending when the text pushes the estimated message over the limit', async () => {
    const mock = stubFetch((url, init) => (url === '/api/messages' && init?.method === 'POST'
      ? jsonResponse({ sentUid: 7 }, 201)
      : new Response(null, { status: 204 })));
    renderCompose();
    fireEvent.change(screen.getByLabelText('Кому'), { target: { value: 'bob@litterkeep.test' } });
    const fits = new File(['hello'], 'fits.txt', { type: 'text/plain' });
    Object.defineProperty(fits, 'size', { value: 19_000_000 });
    fireEvent.change(screen.getByLabelText('Прикрепить файл'), { target: { files: [fits] } });
    await screen.findByText('fits.txt');
    fireEvent.change(screen.getByLabelText('Текст'), { target: { value: 'я'.repeat(34_000) } });
    fireEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('25 МиБ');
    expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/messages' && init?.method === 'POST')).toBe(false);
  });

  it('autosaves a draft every 60 seconds through POST then PUT with the returned uid', async () => {
    vi.useFakeTimers();
    const mock = stubFetch((url, init) => {
      if (url === '/api/drafts' && init?.method === 'POST') return jsonResponse({ mailbox: 'Drafts', uid: 7 }, 201);
      if (url === '/api/drafts/Drafts/7' && init?.method === 'PUT') return jsonResponse({ mailbox: 'Drafts', uid: 8 }, 200);
      if (url === '/api/drafts/Drafts/8' && init?.method === 'PUT') return jsonResponse({ mailbox: 'Drafts', uid: 9 }, 200);
      return new Response(null, { status: 204 });
    });
    renderCompose();
    fireEvent.change(screen.getByLabelText('Тема'), { target: { value: 'Draft' } });
    await act(async () => { await vi.advanceTimersByTimeAsync(60_000); });
    expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/drafts' && init?.method === 'POST')).toBe(true);
    await act(async () => { await vi.advanceTimersByTimeAsync(60_000); });
    expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/drafts/Drafts/7' && init?.method === 'PUT')).toBe(true);
    await act(async () => { await vi.advanceTimersByTimeAsync(60_000); });
    expect(mock.mock.calls.some(([url, init]) => String(url) === '/api/drafts/Drafts/8' && init?.method === 'PUT')).toBe(true);
  });
});
