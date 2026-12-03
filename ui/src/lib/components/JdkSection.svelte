<script lang="ts">
  import { api } from '../api';
  import { t } from '../i18n.svelte';
  import type { JdkListView, UiError } from '../types';

  let view = $state<JdkListView | null>(null);
  let folder = $state('');
  let error = $state<UiError | null>(null);
  let message = $state('');

  async function load() {
    try {
      view = await api.jdkList();
    } catch (e) {
      error = e as UiError;
    }
  }

  $effect(() => {
    load();
  });

  async function add() {
    error = null;
    message = '';
    try {
      await api.jdkAdd(folder.trim());
      folder = '';
      message = t('jdk.added');
      await load();
    } catch (e) {
      error = e as UiError;
    }
  }

  async function remove(path: string) {
    error = null;
    message = '';
    try {
      await api.jdkRemove(path);
      message = t('jdk.removed');
      await load();
    } catch (e) {
      error = e as UiError;
    }
  }
</script>

<h2>{t('jdk.title')}</h2>
<p class="muted">{t('jdk.help')}</p>
{#if error}<div class="error" role="alert">{error.message}</div>{/if}
{#if message}<p role="status">{message}</p>{/if}
{#if view}
  <ul class="majors">
    {#each view.needed as need (need.major)}
      <li class:missing={!need.installed}>
        <strong>Java {need.major}</strong>
        <span>{t('jdk.serves')} {need.minecraft}</span>
        {#if need.hint}
          <span>{t('jdk.missing')} <a href={need.hint.url} target="_blank" rel="noreferrer">{need.hint.name}</a></span>
        {/if}
      </li>
    {/each}
  </ul>

  {#if view.jdks.length === 0}
    <p class="muted">{t('jdk.none')}</p>
  {/if}
  {#each view.jdks as jdk (jdk.path)}
    <section class="jdk">
      <strong>Java {jdk.major}</strong>
      <span>{jdk.version}<br /><span class="muted">{jdk.vendor ?? ''}</span></span>
      <code>{jdk.path}</code>
      <span class="muted">{t(`jdk.source.${jdk.source}`)}</span>
      <button aria-label={t('jdk.removeLabel').replace('{path}', jdk.path)} onclick={() => remove(jdk.path)}>{t('jdk.remove')}</button>
    </section>
  {/each}

  <div class="add">
    <label for="jdk-folder">{t('jdk.folder')}</label>
    <input id="jdk-folder" bind:value={folder} placeholder={t('jdk.folderPlaceholder')} />
    <button onclick={add} disabled={!folder.trim()}>{t('jdk.add')}</button>
  </div>
{/if}

<style>
  .majors { list-style: none; padding: 0; margin: 0 0 10px; display: grid; gap: 4px; max-width: 760px; }
  .majors li { display: grid; grid-template-columns: 70px minmax(140px, 1fr) 2fr; gap: 8px; }
  .majors li.missing strong { color: var(--muted, inherit); }
  .jdk { display: grid; grid-template-columns: 70px minmax(120px, 1fr) minmax(160px, 2fr) auto auto; gap: 8px; align-items: center; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .jdk code { overflow-wrap: anywhere; }
  .add { display: grid; grid-template-columns: auto 1fr auto; gap: 8px; align-items: center; max-width: 760px; margin-top: 10px; }
  @media (max-width: 760px) {
    .jdk, .majors li, .add { grid-template-columns: 1fr; }
  }
</style>
