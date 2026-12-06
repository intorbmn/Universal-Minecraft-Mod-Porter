import { expect, test } from '@playwright/test';

// Creator flow against a mocked backend: new mod -> add a block -> edit a file -> Build screen.
test('create a mod, add a block, edit a file and open Build', async ({ page }) => {
  await page.addInitScript(() => {
    const CODE = 'src/main/java/com/example/demowidget/DemoWidget.java';
    const features: any[] = [];
    const files = [{ path: CODE, generated: false }];
    const disk: Record<string, string> = { [CODE]: 'class DemoWidget {}\n' };
    const calls: any[] = [];
    (window as any).__calls = calls;
    const view = () => ({ project: '/mods/demo_widget', loader: 'fabric', minecraft: '1.20.1', features, written: ['a', 'b'], deleted: [], plan_token: '' });
    (window as any).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string, args: any) => {
        calls.push([cmd, args]);
        if (cmd === 'settings') return { language: 'en' };
        if (cmd === 'sessions') return [];
        if (cmd === 'mod_templates') return {
          skeletons: [{ id: 'fabric-1.20', loader: 'fabric', from: '1.20.1', java: 17 }],
          feature_eras: [],
          features: { block: { hardness: { type: 'float', default: 1.5 } }, item: {}, recipe: {}, creative_tab: {}, command: {} },
        };
        if (cmd === 'create_mod') return { output: '/mods/demo_widget', files: ['build.gradle', 'ummp-mod.toml'], loader_version: null, api_version: null, version_source: 'preview', online_note: null, java: 17, plan_token: 't' };
        if (cmd === 'feature_list') return view();
        if (cmd === 'feature_apply') {
          features.push({ kind: args.kind, id: args.id, props: args.props });
          files.push({ path: 'src/main/resources/data/demo_widget/loot_table/demo_gadget.json', generated: true });
          return view();
        }
        if (cmd === 'mod_files') return [...files];
        if (cmd === 'read_mod_file') return { path: args.path, text: disk[args.path] ?? '', sha256: 'h', generated: false };
        if (cmd === 'save_mod_file') { disk[args.path] = args.text; return null; }
        if (cmd === 'check_build_risk') return null;
        if (cmd === 'plugin:event|listen') return 1;
        if (cmd === 'plugin:event|unlisten') return null;
        return null;
      },
      transformCallback: () => 0,
      unregisterCallback: () => undefined,
    };
  });
  await page.goto('/');
  await page.getByRole('navigation').getByRole('button', { name: 'Create mod' }).click();
  await expect(page.getByRole('heading', { name: 'Create a mod' })).toBeVisible();

  await page.getByLabel('Mod ID').fill('demo_widget');
  await page.getByLabel('Display name').fill('Demo Widget');
  await page.getByLabel('Java package').fill('com.example.demowidget');
  await page.getByRole('button', { name: 'Preview files' }).click();
  await expect(page.getByRole('list', { name: 'Files to create' })).toContainText('ummp-mod.toml');
  await page.locator('main').getByRole('button', { name: 'Create mod' }).click();

  await page.getByLabel('ID', { exact: true }).fill('demo_gadget');
  await page.getByLabel('hardness').fill('3');
  await page.getByRole('button', { name: 'Add feature' }).click();
  await expect(page.getByRole('status')).toContainText('2 files written');
  await expect(page.getByRole('button', { name: /loot_table\/demo_gadget\.json/ })).toContainText('generated');

  await page.getByRole('button', { name: /DemoWidget\.java/ }).click();
  await page.locator('#c-editor').fill('class DemoWidget { }\n');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('status')).toContainText('Saved');

  const calls = await page.evaluate(() => (window as any).__calls);
  const apply = calls.find((c: any[]) => c[0] === 'feature_apply')[1];
  expect(apply).toMatchObject({ action: 'add', kind: 'block', id: 'demo_gadget', props: { hardness: 3 } });

  await page.locator('main').getByRole('button', { name: 'Build' }).click();
  await expect(page.getByRole('heading', { name: 'Create a mod' })).toHaveCount(0);
});
