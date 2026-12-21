import { useState, type FormEvent } from 'react';
import { useNavigate } from 'react-router-dom';
import { ApiError } from '../api/client';
import { useSession } from '../state/session-context';

export function LoginScreen() {
  const { login } = useSession();
  const navigate = useNavigate();
  const [account, setAccount] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setError(''); setBusy(true);
    try { await login(account, password); navigate('/mail/INBOX', { replace: true }); }
    catch (cause) { setError(cause instanceof ApiError ? cause.message : 'Не удалось войти'); }
    finally { setBusy(false); }
  };
  return (
    <main className="container py-5" style={{ maxWidth: '420px' }}>
      <div className="text-center mb-4">
        <div className="lk-brand-mark mx-auto mb-3"><i className="bi bi-envelope-paper-fill" /></div>
        <h1 className="h4 mb-1">Litterkeep Web</h1>
        <p className="text-body-secondary mb-0">Почта вашего сервера</p>
      </div>
      <div className="card shadow-sm border-0"><div className="card-body p-4">
        <form onSubmit={submit}>
          <div className="mb-3">
            <label className="form-label" htmlFor="email">Почта</label>
            <input id="email" type="email" className="form-control" placeholder="alice@litterkeep.test" value={account} onChange={(event) => setAccount(event.target.value)} required autoComplete="username" />
          </div>
          <div className="mb-3">
            <label className="form-label" htmlFor="password">Пароль</label>
            <input id="password" type="password" className="form-control" value={password} onChange={(event) => setPassword(event.target.value)} required autoComplete="current-password" />
          </div>
          {error !== '' && <div className="alert alert-danger py-2" role="alert">{error}</div>}
          <button type="submit" className="btn btn-primary w-100" disabled={busy}>Войти</button>
        </form>
      </div></div>
    </main>
  );
}
