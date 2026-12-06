import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import JdkSection from '../src/lib/components/JdkSection.svelte';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const jdk21 = { path: '/opt/jdk-21', version: '21.0.5', major: 21, vendor: 'Eclipse Adoptium', source: 'standard' };
const hint25 = { vendor: 'Eclipse Adoptium', name: 'Eclipse Temurin 25 (JDK)', url: 'https://adoptium.net/temurin/releases/?version=25' };

function backend(jdks: unknown[]) {
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args?: { path?: string }) => {
    if (command === 'jdk_list') {
      return {
        jdks,
        needed: [
          { major: 21, minecraft: '1.20.5 – 1.21.x', installed: jdks.length > 0, hint: null },
          { major: 25, minecraft: '26.1 and newer', installed: false, hint: hint25 },
        ],
      };
    }
    if (command === 'jdk_add') {
      if (args?.path === '/not-java') throw { kind: 'input', message: '/not-java has no `release` file with JAVA_VERSION' };
      jdks.push({ ...jdk21, path: args?.path, source: 'added' });
      return jdks[jdks.length - 1];
    }
    if (command === 'jdk_remove') {
      jdks.splice(0, jdks.length);
      return undefined;
    }
    return undefined;
  });
}

describe('JDK settings', () => {
  it('lists found JDKs and links the missing Java version', async () => {
    backend([{ ...jdk21 }]);
    render(JdkSection);
    expect(await screen.findByText('/opt/jdk-21')).toBeInTheDocument();
    expect(screen.getByText(/21\.0\.5/)).toBeInTheDocument();
    const link = screen.getByRole('link', { name: /Eclipse Temurin 25/ });
    expect(link).toHaveAttribute('href', hint25.url);
    expect(screen.getByText(/26\.1 and newer/)).toBeInTheDocument();
  });

  it('adds a folder and shows a refused folder with its reason', async () => {
    const jdks: unknown[] = [];
    backend(jdks);
    render(JdkSection);
    const input = await screen.findByLabelText('JDK folder');
    await fireEvent.input(input, { target: { value: '/not-java' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Add JDK' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('release');

    await fireEvent.input(input, { target: { value: '/tools/jdk21' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Add JDK' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('jdk_add', { path: '/tools/jdk21' }));
    expect(await screen.findByText('/tools/jdk21')).toBeInTheDocument();
  });

  it('remove only takes the JDK off the list', async () => {
    backend([{ ...jdk21 }]);
    render(JdkSection);
    await fireEvent.click(await screen.findByRole('button', { name: 'Remove /opt/jdk-21 from the list' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('jdk_remove', { path: '/opt/jdk-21' }));
    expect(await screen.findByRole('status')).toHaveTextContent('No files were deleted');
  });
});
