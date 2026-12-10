<script lang="ts">
  import { api } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { buildProps } from '../lib/featureForm';
  import type {
    CreateModView,
    FeatureView,
    ModFileEntry,
    ModFileText,
    ModTemplatesView,
    UiError,
  } from '../lib/types';

  let {
    onBuild,
    onStartJob = () => {},
    initialProject = '',
  }: {
    onBuild: (path: string) => void;
    onStartJob?: (job: string, project: string) => void;
    initialProject?: string;
  } = $props();

  const KINDS = ['block', 'item', 'recipe', 'creative_tab', 'command'];
  // SHA-256 of empty content: a new file "was empty when opened".
  const EMPTY_SHA = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';

  let templates = $state<ModTemplatesView | null>(null);
  let error = $state<UiError | null>(null);
  let message = $state('');
  let busy = $state(false);

  // New mod form
  let loader = $state('fabric');
  let minecraft = $state('1.20.1');
  let modId = $state('');
  let name = $state('');
  let pkg = $state('');
  let output = $state('');
  let preview = $state<CreateModView | null>(null);
  let openPath = $state('');

  // Open project
  let project = $state('');
  let features = $state<FeatureView | null>(null);
  let files = $state<ModFileEntry[]>([]);

  // Feature form
  let kind = $state('block');
  let featureId = $state('');
  let values = $state<Record<string, string | boolean>>({});
  let force = $state(false);

  // Editor
  let opened = $state<ModFileText | null>(null);
  let text = $state('');
  let newPath = $state('');
  let dirty = $derived(opened !== null && text !== opened.text);

  let loaders = $derived([...new Set((templates?.skeletons ?? []).map((s) => s.loader))]);
  let versions = $derived((templates?.skeletons ?? []).filter((s) => s.loader === loader));
  let specs = $derived(templates?.features[kind] ?? {});

  $effect(() => {
    api.modTemplates().then((v) => (templates = v)).catch((e: UiError) => (error = e));
  });

  // Back from an AI job: reopen the mod it worked on, with the files it wrote.
  $effect(() => {
    if (initialProject) void run(() => load(initialProject));
  });

  // AI feature
  let aiRequest = $state('');
  let aiProvider = $state('anthropic');
  $effect(() => {
    api.settings().then((s) => (aiProvider = s.ai_provider ?? 'anthropic')).catch(() => {});
  });

  const changeProvider = (next: string) => run(async () => {
    const s = await api.settings();
    await api.saveSettings({ ...s, ai_provider: next });
    aiProvider = next;
  });

  const writeWithAi = () => run(async () => {
    if (dirty) throw new Error(t('creator.unsaved'));
    onStartJob(await api.startAiFeature(project, aiRequest.trim()), project);
  });

  function spec(dryRun: boolean) {
    return {
      loader,
      minecraft: minecraft.trim(),
      modId: modId.trim(),
      name: name.trim(),
      package: pkg.trim(),
      output: output.trim() || null,
      dryRun,
    };
  }

  async function run(task: () => Promise<void>) {
    error = null;
    message = '';
    busy = true;
    try {
      await task();
    } catch (e) {
      error = e instanceof Error ? { kind: 'input', message: e.message } : (e as UiError);
    } finally {
      busy = false;
    }
  }

  // Any change to the form invalidates the preview, so Create always matches what was shown.
  $effect(() => {
    spec(true);
    preview = null;
  });

  const previewMod = () => run(async () => {
    preview = await api.createMod(spec(true));
  });

  const createMod = () => run(async () => {
    const view = await api.createMod(spec(false));
    await load(view.output);
    message = t('creator.created');
  });

  async function load(path: string) {
    features = await api.featureList(path);
    files = await api.modFiles(path);
    project = path;
    opened = null;
    text = '';
  }

  const openProject = () => run(() => load(openPath.trim()));

  function close() {
    project = '';
    features = null;
    files = [];
    opened = null;
  }

  const addFeature = () => run(async () => {
    const props = buildProps(specs, values);
    const view = await api.featureApply(project, 'add', kind, featureId.trim(), props, force, false);
    features = view;
    files = await api.modFiles(project);
    featureId = '';
    values = {};
    message = t('creator.featureAdded').replace('{n}', String(view.written.length));
  });

  const removeFeature = (k: string, id: string) => run(async () => {
    features = await api.featureApply(project, 'remove', k, id, null, force, false);
    files = await api.modFiles(project);
    if (opened && !files.some((f) => f.path === opened?.path)) opened = null;
    message = t('creator.featureRemoved');
  });

  const openFile = (path: string) => run(async () => {
    if (dirty) throw new Error(t('creator.unsaved'));
    opened = await api.readModFile(project, path);
    text = opened.text;
  });

  function discard() {
    if (opened) text = opened.text;
  }

  const save = () => run(async () => {
    if (!opened) return;
    await api.saveModFile(project, opened.path, text, opened.sha256);
    opened = await api.readModFile(project, opened.path);
    text = opened.text;
    message = t('creator.saved');
  });

  const createFile = () => run(async () => {
    if (dirty) throw new Error(t('creator.unsaved'));
    const path = newPath.trim();
    await api.saveModFile(project, path, '', EMPTY_SHA);
    files = await api.modFiles(project);
    newPath = '';
    opened = await api.readModFile(project, path);
    text = opened.text;
  });
</script>

<h2>{t('creator.title')}</h2>
{#if error}<div class="error" role="alert">{error.message}</div>{/if}
{#if message}<p role="status">{message}</p>{/if}

{#if !project}
  <p class="muted">{t('creator.help')}</p>
  <section class="card">
    <h3>{t('creator.new')}</h3>
    <div class="grid">
      <label for="c-loader">{t('creator.loader')}</label>
      <select id="c-loader" bind:value={loader}>
        {#each loaders as l (l)}<option value={l}>{l}</option>{/each}
      </select>
      <label for="c-mc">{t('creator.minecraft')}</label>
      <span>
        <input id="c-mc" bind:value={minecraft} list="c-mc-list" />
        <datalist id="c-mc-list">
          {#each versions as v (v.id)}<option value={v.from}>Java {v.java}</option>{/each}
        </datalist>
      </span>
      <label for="c-id">{t('creator.modId')}</label>
      <input id="c-id" bind:value={modId} placeholder="demo_widget" />
      <label for="c-name">{t('creator.name')}</label>
      <input id="c-name" bind:value={name} placeholder="Demo Widget" />
      <label for="c-pkg">{t('creator.package')}</label>
      <input id="c-pkg" bind:value={pkg} placeholder="com.example.demowidget" />
      <label for="c-out">{t('creator.output')}</label>
      <input id="c-out" bind:value={output} placeholder={t('creator.outputDefault')} />
    </div>
    <div class="row">
      <button disabled={busy} onclick={previewMod}>{t('creator.preview')}</button>
      <button class="primary" disabled={busy || !preview} onclick={createMod}>{t('creator.create')}</button>
    </div>
    {#if preview}
      <p>{t('creator.willCreate').replace('{n}', String(preview.files.length))} <code>{preview.output}</code> (Java {preview.java})</p>
      <ul class="files" aria-label={t('creator.previewFiles')}>
        {#each preview.files as f (f)}<li><code>{f}</code></li>{/each}
      </ul>
    {/if}
  </section>

  <section class="card">
    <h3>{t('creator.open')}</h3>
    <div class="row">
      <label for="c-open">{t('creator.projectFolder')}</label>
      <input id="c-open" bind:value={openPath} />
      <button disabled={busy || !openPath.trim()} onclick={openProject}>{t('creator.openButton')}</button>
    </div>
  </section>
{:else}
  <div class="row">
    <code>{project}</code>
    {#if features}<span class="muted">{features.loader}, Minecraft {features.minecraft}</span>{/if}
    <span class="spacer"></span>
    <button class="primary" disabled={dirty} onclick={() => onBuild(project)}>{t('creator.build')}</button>
    <button disabled={dirty} onclick={close}>{t('creator.close')}</button>
  </div>

  <section class="card">
    <h3>{t('creator.features')}</h3>
    {#if features && features.features.length === 0}<p class="muted">{t('creator.noFeatures')}</p>{/if}
    <ul class="features">
      {#each features?.features ?? [] as f (f.kind + ':' + f.id)}
        <li>
          <strong>{f.kind}</strong> <code>{f.id}</code>
          <button aria-label={t('creator.removeLabel').replace('{id}', f.id)} disabled={busy} onclick={() => removeFeature(f.kind, f.id)}>{t('creator.remove')}</button>
        </li>
      {/each}
    </ul>
    <div class="grid">
      <label for="f-kind">{t('creator.kind')}</label>
      <select id="f-kind" bind:value={kind} onchange={() => (values = {})}>
        {#each KINDS as k (k)}<option value={k}>{k}</option>{/each}
      </select>
      <label for="f-id">{t('creator.featureId')}</label>
      <input id="f-id" bind:value={featureId} placeholder="demo_gadget" />
      {#each Object.entries(specs) as [prop, s] (kind + prop)}
        <label for={`f-${prop}`}>{prop}{s.required ? ' *' : ''}</label>
        {#if s.type === 'bool'}
          <input id={`f-${prop}`} type="checkbox" checked={Boolean(values[prop] ?? s.default)} onchange={(e) => (values[prop] = e.currentTarget.checked)} />
        {:else if s.type === 'enum'}
          <select id={`f-${prop}`} value={String(values[prop] ?? s.default ?? '')} onchange={(e) => (values[prop] = e.currentTarget.value)}>
            {#if s.default === undefined}<option value=""></option>{/if}
            {#each s.values ?? [] as v (v)}<option value={v}>{v}</option>{/each}
          </select>
        {:else if s.type === 'text_list' || s.type === 'ref_list' || s.type === 'ref_map'}
          <textarea id={`f-${prop}`} rows="3" placeholder={t(`creator.hint.${s.type}`)} value={String(values[prop] ?? '')} oninput={(e) => (values[prop] = e.currentTarget.value)}></textarea>
        {:else}
          <input id={`f-${prop}`} inputmode={s.type === 'int' || s.type === 'float' ? 'decimal' : undefined} placeholder={s.default === undefined ? '' : String(s.default)} value={String(values[prop] ?? '')} oninput={(e) => (values[prop] = e.currentTarget.value)} />
        {/if}
      {/each}
    </div>
    <label class="ack"><input type="checkbox" bind:checked={force} /> {t('creator.force')}</label>
    <button class="primary" disabled={busy || !featureId.trim()} onclick={addFeature}>{t('creator.addFeature')}</button>
  </section>

  <section class="card">
    <h3>{t('creator.ai')}</h3>
    <p class="muted">{t('creator.aiHelp')}</p>
    <div class="grid">
      <label for="ai-provider">{t('settings.provider')}</label>
      <select id="ai-provider" value={aiProvider} disabled={busy} onchange={(e) => changeProvider(e.currentTarget.value)}>
        <option value="anthropic">Anthropic</option>
        <option value="openai">OpenAI</option>
      </select>
      <label for="ai-request">{t('creator.aiRequest')}</label>
      <textarea id="ai-request" rows="4" bind:value={aiRequest} placeholder={t('creator.aiPlaceholder')}></textarea>
    </div>
    <button class="primary" disabled={busy || !aiRequest.trim()} onclick={writeWithAi}>{t('creator.aiStart')}</button>
  </section>

  <section class="card">
    <h3>{t('creator.files')}</h3>
    <div class="split">
      <ul class="tree" aria-label={t('creator.files')}>
        {#each files as f (f.path)}
          <li>
            <button class:current={opened?.path === f.path} onclick={() => openFile(f.path)}>
              {f.path}{#if f.generated} <span class="tag">{t('creator.generated')}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
      <div class="pane">
        {#if opened}
          <label for="c-editor"><code>{opened.path}</code></label>
          {#if opened.generated}<p class="muted">{t('creator.generatedNote')}</p>{/if}
          <textarea id="c-editor" spellcheck="false" readonly={opened.generated} bind:value={text}></textarea>
          <div class="row">
            <button class="primary" disabled={busy || !dirty || opened.generated} onclick={save}>{t('creator.save')}</button>
            <button disabled={!dirty} onclick={discard}>{t('creator.discard')}</button>
          </div>
        {:else}
          <p class="muted">{t('creator.pickFile')}</p>
        {/if}
        <div class="row">
          <label for="c-new">{t('creator.newFile')}</label>
          <input id="c-new" bind:value={newPath} placeholder="src/main/java/com/example/demowidget/DemoGadget.java" />
          <button disabled={busy || !newPath.trim()} onclick={createFile}>{t('creator.createFile')}</button>
        </div>
      </div>
    </div>
  </section>
{/if}

<style>
  .card { margin: 16px 0; }
  .grid { display: grid; grid-template-columns: max-content minmax(0, 28rem); gap: 8px 12px; align-items: center; }
  .row { display: flex; gap: 8px; align-items: center; margin: 8px 0; flex-wrap: wrap; }
  .spacer { flex: 1; }
  .files { max-height: 12rem; overflow: auto; }
  .features { list-style: none; padding: 0; }
  .features li { display: flex; gap: 8px; align-items: center; margin: 4px 0; }
  .ack { display: flex; gap: 8px; align-items: center; margin: 12px 0; }
  .split { display: grid; grid-template-columns: minmax(14rem, 1fr) 2fr; gap: 12px; }
  .tree { list-style: none; padding: 0; margin: 0; max-height: 32rem; overflow: auto; }
  .tree button { width: 100%; text-align: left; font-family: ui-monospace, monospace; font-size: 0.85em; }
  .tree button.current { font-weight: 700; }
  .tag { font-size: 0.75em; opacity: 0.7; }
  .pane textarea { width: 100%; min-height: 24rem; font-family: ui-monospace, monospace; font-size: 0.9em; tab-size: 4; }
  @media (max-width: 800px) { .split, .grid { grid-template-columns: 1fr; } }
</style>
