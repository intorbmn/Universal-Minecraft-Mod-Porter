import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import Creator from '../src/screens/Creator.svelte';
import { buildProps, convertProp } from '../src/lib/featureForm';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const templates = {
  skeletons: [{ id: 'fabric-1.20', loader: 'fabric', from: '1.20.1', java: 17 }],
  feature_eras: [],
  features: {
    block: {
      name: { type: 'text' },
      hardness: { type: 'float', min: 0, max: 50, default: 1.5 },
      light: { type: 'int', min: 0, max: 15, default: 0 },
      requires_tool: { type: 'bool', default: false },
    },
    item: { name: { type: 'text' } },
    recipe: { keys: { type: 'ref_map' } },
    creative_tab: {},
    command: {},
  },
};

const CODE = 'src/main/java/com/example/demowidget/DemoWidget.java';
const GEN = 'src/main/resources/assets/demo_widget/blockstates/demo_gadget.json';

function backend() {
  const features: { kind: string; id: string; props: Record<string, unknown> }[] = [];
  const files = [{ path: CODE, generated: false }, { path: 'ummp-mod.toml', generated: false }];
  const disk: Record<string, string> = { [CODE]: 'class DemoWidget {}\n', 'ummp-mod.toml': '' };
  const view = () => ({ project: '/mods/demo_widget', loader: 'fabric', minecraft: '1.20.1', features, written: [GEN], deleted: [], plan_token: '' });
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string, args: any) => {
    switch (cmd) {
      case 'mod_templates': return templates;
      case 'settings': return { ai_provider: 'openai' };
      case 'start_ai_feature': return 'job-1';
      case 'create_mod': return { output: '/mods/demo_widget', files: ['build.gradle', 'ummp-mod.toml'], loader_version: null, api_version: null, version_source: 'preview', online_note: null, java: 17, plan_token: 't' };
      case 'feature_list': return view();
      case 'feature_apply':
        if (args.action === 'add') {
          features.push({ kind: args.kind, id: args.id, props: args.props });
          files.push({ path: GEN, generated: true });
          disk[GEN] = '{}';
        }
        return view();
      case 'mod_files': return [...files];
      case 'read_mod_file': return { path: args.path, text: disk[args.path], sha256: `sha:${disk[args.path]}`, generated: args.path === GEN };
      case 'save_mod_file':
        if (args.openedSha256 !== `sha:${disk[args.path] ?? ''}`) {
          throw { kind: 'input', message: `${args.path} changed on disk since it was opened; reopen it before saving` };
        }
        disk[args.path] = args.text;
        return undefined;
      default: return undefined;
    }
  });
  return disk;
}

describe('feature form', () => {
  it('types numbers, lists and maps, and leaves empty fields to their default', () => {
    expect(convertProp({ type: 'int' }, '7')).toBe(7);
    expect(convertProp({ type: 'float' }, '')).toBeUndefined();
    expect(() => convertProp({ type: 'int' }, '2.5')).toThrow(/whole number/);
    expect(convertProp({ type: 'ref_list' }, 'a:b, c:d\ne:f')).toEqual(['a:b', 'c:d', 'e:f']);
    expect(convertProp({ type: 'ref_map' }, '#=demo:gadget\nI = demo:stick')).toEqual({ '#': 'demo:gadget', I: 'demo:stick' });
    expect(() => buildProps({ keys: { type: 'ref_map' } }, { keys: 'nope' })).toThrow(/^keys: /);
    expect(buildProps(templates.features.block, { hardness: '3', name: ' ', requires_tool: true })).toEqual({ hardness: 3, requires_tool: true });
  });
});

describe('Creator screen', () => {
  it('previews before creating, then adds a typed feature', async () => {
    backend();
    const onBuild = vi.fn();
    render(Creator, { onBuild });
    const create = await screen.findByRole('button', { name: 'Create mod' });
    expect(create).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Mod ID'), { target: { value: 'demo_widget' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Preview files' }));
    const list = await screen.findByRole('list', { name: 'Files to create' });
    expect(within(list).getByText('ummp-mod.toml')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('create_mod', { spec: expect.objectContaining({ modId: 'demo_widget', dryRun: true }) });

    await fireEvent.click(create);
    expect(await screen.findByText('/mods/demo_widget')).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('create_mod', { spec: expect.objectContaining({ dryRun: false }) });

    await fireEvent.input(await screen.findByLabelText('ID'), { target: { value: 'demo_gadget' } });
    await fireEvent.input(screen.getByLabelText('hardness'), { target: { value: '4' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Add feature' }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('feature_apply', {
      project: '/mods/demo_widget', action: 'add', kind: 'block', id: 'demo_gadget', props: { hardness: 4 }, force: false, dryRun: false,
    }));
    expect(await screen.findByRole('button', { name: 'Remove demo_gadget' })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: 'Build' }));
    expect(onBuild).toHaveBeenCalledWith('/mods/demo_widget');
  });

  it('saves with the hash it opened, shows conflicts, and refuses to switch away from unsaved text', async () => {
    const disk = backend();
    render(Creator, { onBuild: vi.fn() });
    await fireEvent.input(await screen.findByLabelText('Mod folder'), { target: { value: '/mods/demo_widget' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Open' }));
    await fireEvent.click(await screen.findByRole('button', { name: CODE }));
    const editor = await screen.findByLabelText(CODE);
    const save = screen.getByRole('button', { name: 'Save' });
    expect(save).toBeDisabled();
    await fireEvent.input(editor, { target: { value: 'class DemoWidget { int a; }\n' } });
    await fireEvent.click(screen.getByRole('button', { name: 'ummp-mod.toml' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Save or discard');
    await fireEvent.click(save);
    await waitFor(() => expect(disk[CODE]).toBe('class DemoWidget { int a; }\n'));
    expect(invoke).toHaveBeenCalledWith('save_mod_file', expect.objectContaining({ openedSha256: 'sha:class DemoWidget {}\n' }));

    // The file changes behind the editor's back: the next save is refused with the core message.
    disk[CODE] = 'changed elsewhere';
    await fireEvent.input(editor, { target: { value: 'mine' } });
    await fireEvent.click(save);
    expect(await screen.findByRole('alert')).toHaveTextContent('changed on disk');
    expect(disk[CODE]).toBe('changed elsewhere');
  });

  it('opens generated files read-only', async () => {
    backend();
    render(Creator, { onBuild: vi.fn() });
    await fireEvent.input(await screen.findByLabelText('Mod folder'), { target: { value: '/mods/demo_widget' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Open' }));
    await fireEvent.input(await screen.findByLabelText('ID'), { target: { value: 'demo_gadget' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Add feature' }));
    await screen.findByRole('button', { name: 'Remove demo_gadget' });
    await fireEvent.click(await screen.findByRole('button', { name: /demo_gadget\.json.*generated/ }));
    expect(await screen.findByLabelText(GEN)).toHaveAttribute('readonly');
    expect(screen.getByText(/Change the feature instead/)).toBeInTheDocument();
  });

  it('starts an AI feature job for the open mod and comes back to it', async () => {
    backend();
    const onStartJob = vi.fn();
    render(Creator, { onBuild: vi.fn(), onStartJob, initialProject: '/mods/demo_widget' });
    const write = await screen.findByRole('button', { name: 'Write with AI' });
    expect(write).toBeDisabled();
    await waitFor(() => expect(screen.getByLabelText('AI provider')).toHaveValue('openai'));
    await fireEvent.input(screen.getByLabelText('Feature'), { target: { value: '  a pad that gives speed  ' } });
    await fireEvent.click(write);
    await waitFor(() => expect(onStartJob).toHaveBeenCalledWith('job-1', '/mods/demo_widget'));
    expect(invoke).toHaveBeenCalledWith('start_ai_feature', { project: '/mods/demo_widget', request: 'a pad that gives speed' });
  });
});
