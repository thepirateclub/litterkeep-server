# Litterkeep Web (webmail-ui)

Фронтенд собственной веб-почты Litterkeep: React, TypeScript и Vite. Сборка кладётся в `dist/` и отдаётся сервисом `litterkeep-webmail`.

## Команды

Запускать из каталога `webmail-ui`:

- `npm run lint` - проверка кода ESLint.
- `npm test '--' --run` - однократный прогон тестов Vitest.
- `npm run build` - проверка типов и сборка в `dist/`.
- `npm run dev` - сервер разработки Vite.

Одиночный файл тестов: `npm test '--' --run src/api/client.test.ts`.
