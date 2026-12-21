# Litterkeep Web (webmail-ui)

Frontend of Litterkeep's own webmail: React, TypeScript and Vite. The build is placed in `dist/` and served by the `litterkeep-webmail` service.

## Commands

Run from the `webmail-ui` directory:

- `npm run lint` - ESLint check.
- `npm test '--' --run` - single Vitest run.
- `npm run build` - type check and build into `dist/`.
- `npm run dev` - Vite development server.

Single test file: `npm test '--' --run src/api/client.test.ts`.
