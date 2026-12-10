// The only file that calls `invoke` (ADR 0004: the UI talks to application services only).
import { invoke } from '@tauri-apps/api/core';
import type {
  CreateModView,
  FeatureView,
  ModFileEntry,
  ModFileText,
  ModTemplatesView,
  NewModSpec,
  Jdk,
  JdkListView,
  AnalysisView,
  AiKeySaved,
  AiKeyStatus,
  BuildJobRequest,
  JobView,
  PackRequest,
  PlanRequest,
  PlanView,
  PortRequest,
  RiskLevel,
  RiskView,
  SessionView,
  SettingsView,
  TargetsView,
  UiError,
} from './types';

/** Turns whatever `invoke` rejected with into a `UiError` the screens can show. */
export function toUiError(e: unknown): UiError {
  if (e && typeof e === 'object' && 'kind' in e && 'message' in e) {
    return e as UiError;
  }
  return { kind: 'internal', message: String(e) };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toUiError(e);
  }
}

export const api = {
  analyze: (input: string) => call<AnalysisView>('analyze', { input }),
  scan: (input: string) => call<RiskView>('scan', { input }),
  sessions: (limit = 10) => call<SessionView[]>('sessions', { limit }),
  targets: () => call<TargetsView>('targets'),
  plan: (request: PlanRequest) => call<PlanView>('plan', { request }),
  startPort: (request: PortRequest) => call<string>('start_port', { request }),
  startMigrateInPlace: (request: PlanRequest, reviewed: boolean) =>
    call<string>('start_migrate_in_place', { request, reviewed }),
  job: (id: string) => call<JobView>('job', { id }),
  cancel: (id: string) => call<void>('cancel', { id }),
  rollback: (project: string, checkpoint: string | null) =>
    call<void>('rollback', { project, checkpoint }),
  openOutput: (id: string) => call<void>('open_output', { id }),
  settings: () => call<SettingsView>('settings'),
  saveSettings: (value: SettingsView) => call<void>('save_settings', { value }),
  setSecret: (name: string, value: string) => call<void>('set_secret', { name, value }),
  hasSecret: (name: string) => call<boolean>('has_secret', { name }),
  deleteSecret: (name: string) => call<void>('delete_secret', { name }),
  checkBuildRisk: (path: string, local: boolean) =>
    call<RiskLevel | null>('check_build_risk', { path, local }),
  startBuild: (request: BuildJobRequest) => call<string>('start_build', { request }),
  startPack: (request: PackRequest) => call<string>('start_pack', { request }),
  startAiAssist: (request: PlanRequest) => call<string>('start_ai_assist', { request }),
  startAiFeature: (project: string, request: string) =>
    call<string>('start_ai_feature', { project, request }),
  aiKeyStatus: (provider: string) => call<AiKeyStatus>('ai_key_status', { provider }),
  aiKeySave: (provider: string, key: string, baseUrl: string | null) =>
    call<AiKeySaved>('ai_key_save', { provider, key, baseUrl }),
  aiKeyDelete: (provider: string) => call<void>('ai_key_delete', { provider }),
  decide: (approval: string, approve: boolean) => call<void>('decide', { approval, approve }),
  jdkList: () => call<JdkListView>('jdk_list'),
  jdkAdd: (path: string) => call<Jdk>('jdk_add', { path }),
  jdkRemove: (path: string) => call<void>('jdk_remove', { path }),
  modTemplates: () => call<ModTemplatesView>('mod_templates'),
  createMod: (spec: NewModSpec) => call<CreateModView>('create_mod', { spec }),
  featureList: (project: string) => call<FeatureView>('feature_list', { project }),
  featureApply: (
    project: string,
    action: 'add' | 'set' | 'remove',
    kind: string,
    id: string,
    props: Record<string, unknown> | null,
    force: boolean,
    dryRun: boolean,
  ) => call<FeatureView>('feature_apply', { project, action, kind, id, props, force, dryRun }),
  modFiles: (project: string) => call<ModFileEntry[]>('mod_files', { project }),
  readModFile: (project: string, path: string) => call<ModFileText>('read_mod_file', { project, path }),
  saveModFile: (project: string, path: string, text: string, openedSha256: string) =>
    call<void>('save_mod_file', { project, path, text, openedSha256 }),
};
