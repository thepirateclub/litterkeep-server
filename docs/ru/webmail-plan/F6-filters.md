# Задача F6: Страница фильтров и сборка

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): там собраны общие ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail-ui/src/screens/FiltersScreen.tsx`, `webmail-ui/src/screens/FiltersScreen.test.tsx`
- Изменить: `webmail-ui/src/App.tsx`

**Интерфейсы:**
- Использует: `request`, `FiltersResponse` из F1; `jsonResponse`, `stubFetch` из F1.
- Предоставляет: `screens/FiltersScreen.tsx` экспортирует `FiltersScreen`; маршрут `/filters` отображает его; `npm run build` записывает `webmail-ui/dist`.

- [ ] **Step 1: Написать падающие тесты**
Создайте `webmail-ui/src/screens/FiltersScreen.test.tsx`:
```tsx
import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { jsonResponse, stubFetch } from '../test/http';
import { FiltersScreen } from './FiltersScreen';

afterEach(() => { vi.unstubAllGlobals(); });

describe('FiltersScreen', () => {
  it('renders scripts and the active script source', async () => {
    stubFetch(() => jsonResponse({
      scripts: [{ name: 'main', active: true }, { name: 'vacation', active: false }],
      active: { name: 'main', source: 'keep;' },
    }));
    render(<FiltersScreen />);
    expect(await screen.findByText('main')).toBeInTheDocument();
    expect(screen.getByText('vacation')).toBeInTheDocument();
    expect(screen.getByText('активен')).toBeInTheDocument();
    expect(screen.getByText('keep;')).toBeInTheDocument();
  });
  it('renders the empty state', async () => {
    stubFetch(() => jsonResponse({ scripts: [], active: null }));
    render(<FiltersScreen />);
    expect(await screen.findByText('Скриптов фильтрации нет.')).toBeInTheDocument();
  });
});
```
Запуск: `npm test '--' --run src/screens/FiltersScreen.test.tsx`
Ожидается: FAIL, `Failed to resolve import "./FiltersScreen" from "src/screens/FiltersScreen.test.tsx". Does the file exist?`.
- [ ] **Step 2: Написать экран фильтров**
Создайте `webmail-ui/src/screens/FiltersScreen.tsx`:
```tsx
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
```
- [ ] **Step 3: Подключить маршрут экрана фильтров**
В `webmail-ui/src/App.tsx` добавьте `import { FiltersScreen } from './screens/FiltersScreen';` и добавьте `<Route path="/filters" element={<FiltersScreen />} />` во вложенные маршруты `AppLayout`.
- [ ] **Step 4: Описать вывод сборки и раскладку образа**
Пакет фронтенда уже игнорирует `node_modules` и `dist` в `webmail-ui/.gitignore`, поэтому корневой `.gitignore` в новой строке не нуждается. Образ контейнера, собираемый в T19, копирует `webmail-ui/dist` в `/srv/webmail` (`deploy/webmail/Dockerfile:16`); этот каталог служит значением `WEBMAIL_STATIC_DIR` для сервиса. Вывод сборки никогда не коммитится.
- [ ] **Step 5: Запустить тесты и сборку**
Запуск: `npm test '--' --run` из `webmail-ui`
Ожидается: PASS, 29 тестов в 8 файлах (27 из F1-F5, 2 в `FiltersScreen.test.tsx`).
Запуск: `npm run build` из `webmail-ui`
Ожидается: PASS; `Test-Path webmail-ui/dist/index.html` из корня репозитория возвращает `True`.
- [ ] **Step 6: Сделать коммит**
```powershell
git add webmail-ui docs/webmail-plan/F6-filters.md docs/ru/webmail-plan/F6-filters.md
git commit -m "feat: add webmail filters screen"
```
