import { useCallback, useEffect, useState } from 'react';
import { request } from '../api/client';
import type { FiltersResponse } from '../api/types';

export function FiltersScreen() {
  const [data, setData] = useState<FiltersResponse | null>(null);
  const [error, setError] = useState('');

  const load = useCallback(() => {
    void request<FiltersResponse>('GET', '/api/filters').then(
      (filters) => { setData(filters); setError(''); },
      (cause: unknown) => { setError(cause instanceof Error ? cause.message : 'Не удалось загрузить фильтры'); },
    );
  }, []);
  useEffect(() => { load(); }, [load]);

  return (
    <>
      <div className="d-flex align-items-center gap-2 px-3 py-2 border-bottom">
        <span className="fw-semibold">Фильтры почты</span>
        <span className="badge text-bg-light border">ManageSieve</span>
        <button type="button" className="btn btn-sm btn-primary ms-auto" disabled><i className="bi bi-plus-lg me-1" />Новый фильтр</button>
      </div>
      <div className="p-4 flex-grow-1">
        <p className="text-body-secondary">Фильтры выполняются на сервере при доставке письма. В первой версии доступен просмотр наборов и активного скрипта.</p>
        {error !== '' && <div className="alert alert-danger py-2" role="alert">{error}</div>}
        {data !== null && data.scripts.length === 0 && <div className="text-body-secondary">Скриптов фильтрации нет.</div>}
        {data !== null && data.scripts.length > 0 && (
          <div className="row g-3">
            <div className="col-12 col-lg-4">
              <div className="list-group">
                {data.scripts.map((script) => (
                  <div key={script.name} className={'list-group-item' + (script.active ? ' active' : '')}>
                    <div className="d-flex justify-content-between align-items-center">
                      <span>{script.name}</span>
                      <span className={'badge ' + (script.active ? 'text-bg-light' : 'text-bg-secondary')}>{script.active ? 'активен' : 'выключен'}</span>
                    </div>
                  </div>
                ))}
              </div>
            </div>
            <div className="col-12 col-lg-8">
              {data.active === null ? (
                <div className="text-body-secondary">Активный скрипт не выбран.</div>
              ) : (
                <>
                  <pre className="lk-code mb-0">{data.active.source}</pre>
                  <div className="d-flex align-items-center gap-2 mt-3">
                    <span className="text-body-secondary small">Скрипт {data.active.name} загружен с сервера</span>
                    <button type="button" className="btn btn-sm btn-light border ms-auto" disabled><i className="bi bi-pencil me-1" />Изменить</button>
                  </div>
                </>
              )}
            </div>
          </div>
        )}
      </div>
    </>
  );
}
