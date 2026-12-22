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
