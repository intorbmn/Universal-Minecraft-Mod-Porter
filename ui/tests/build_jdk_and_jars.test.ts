import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Build from '../src/screens/Build.svelte';
import Report from '../src/screens/Report.svelte';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const missingJdk =
  'Minecraft 1.21.1 needs Java 21, and no JDK 21 was found. Install Eclipse Temurin 21 (JDK) from https://adoptium.net/temurin/releases/?version=21 (UMMP does not download it), then UMMP finds it; or add its folder in Settings > Java or with `ummp jdk add`.';

describe('build in the app', () => {
  it('a local build says the first build needs the network and links Java settings when the JDK is missing', async () => {
    invoke.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === 'check_build_risk') return null;
      if (command === 'start_build') throw { kind: 'input', message: missingJdk };
      return undefined;
    });
    const onOpenSettings = vi.fn();
    render(Build, { path: '/mods/demo_widget', onStart: vi.fn(), onOpenSettings });
    await fireEvent.change(await screen.findByLabelText('Build backend'), { target: { value: 'local' } });
    expect(await screen.findByText(/first build downloads/i)).toBeInTheDocument();
    const startButton = await screen.findByRole('button', { name: 'Start build' });
    await waitFor(() => expect(startButton).toBeEnabled());
    await fireEvent.click(startButton);
    expect(await screen.findByRole('alert')).toHaveTextContent('Java 21');
    await fireEvent.click(screen.getByRole('button', { name: 'Open Java settings' }));
    expect(onOpenSettings).toHaveBeenCalled();
  });

  it('the build report lists the mod jars', async () => {
    invoke.mockReset();
    const job = {
      id: 'job-b', session: null, step: 'done', state: 'Succeeded', progress: { done: 3, total: 3 }, log: [], error: null,
      result: {
        passed: true, stages_passed: 1, stages_run: 1, workdir: '/work/demo-1', report: '# ok',
        jars: ['/work/demo-1/build/libs/demo_widget-1.0.0.jar'],
      },
    };
    render(Report, { job, input: '/mods/demo_widget', onBuild: vi.fn() });
    expect(await screen.findByText('/work/demo-1/build/libs/demo_widget-1.0.0.jar')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Mod files (.jar)' })).toBeInTheDocument();
  });
});
