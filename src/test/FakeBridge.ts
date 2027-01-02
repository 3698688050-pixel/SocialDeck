import type { AppBridge } from '../bridge';
import type {
  NotificationAction,
  NotificationStatus,
  PreviewAudio,
  SoundSettingsData,
} from '../notifications';
import type {
  Languages,
  Preferences,
  SiteId,
  Snippet,
  SnippetAction,
  SnippetState,
  Snapshot,
  WebLanguage,
  Workspace,
  WorkspaceAction,
  WorkspaceIndex,
  WorkspaceState,
} from '../model';
import { SITE_ORDER, SOCIAL_ORDER } from '../model';
import type {
  MailAccount,
  MailAccountAction,
  MailAccountsState,
  MailBody,
  MailCapabilities,
  MailMessage,
  MailWorkspaceAction,
  MailWorkspaceResponse,
  NotificationEvent,
} from '../mail';

const HOSTS: Record<SiteId, string> = {
  whatsapp: 'web.whatsapp.com',
  x: 'x.com',
  instagram: 'www.instagram.com',
  telegram: 'web.telegram.org',
  muse: 'muse.ai',
};

const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value)) as T;
const emptyOverrides = (): (WebLanguage | null)[] => SITE_ORDER.map(() => null);

/** In-memory model of the real Rust bridge for UI interaction tests. */
export class FakeBridge implements AppBridge {
  calls: string[] = [];
  fail: Partial<Record<keyof AppBridge, boolean>> = {};
  failWorkspaceKinds: WorkspaceAction['kind'][] = [];
  reloadFailures: SiteId[] = [];
  preferences: Preferences = {
    theme: 'dark',
    languages: { ui: 'zhHans', web: 'interface' },
  };
  index: WorkspaceIndex = {
    version: 1,
    active: 'default',
    legacy: true,
    spaces: [
      {
        id: 'default',
        name: '个人',
        archived: false,
        lastSite: 'whatsapp',
        split: false,
        left: 'whatsapp',
        right: 'instagram',
        focus: 'left',
        ratioPercent: 50,
        overrides: emptyOverrides(),
      },
    ],
  };
  snapshot: Snapshot = {
    deck: { split: false, collapsed: false, focus: 'left', ratio: 50,
      panes: [{site: 'whatsapp', phase: 'ready', host: HOSTS.whatsapp, canBack: false, canForward: false}] },
    workspace: 'default',
    active: 'whatsapp',
    target: 'whatsapp',
    phase: 'ready',
    host: HOSTS.whatsapp,
    blocked: null,
    saved: true,
    panel: 'rail',
  };
  private listener: ((snapshot: Snapshot) => void) | undefined;
  private applied = new Map<string, (string | null)[]>();
  private startupLanguages: Languages = { ui: 'zhHans', web: 'interface' };
  private workspaceCounter = 0;
  private snippetCounter = 0;
  private snippetStore = new Map<string, Snippet[]>();
  private mailStore = new Map<string, MailAccount[]>();
  readonly mailMessages = new Map<string, MailMessage[]>();
  readonly mailBodies = new Map<string, MailBody>();
  private mailCounter = 0;
  readonly notificationEvents = new Map<string, NotificationEvent[]>();
  readonly mailCapabilities = new Map<string, Record<string, MailCapabilities>>();
  readonly notificationStore = new Map<string, NotificationStatus>();
  soundSettings: SoundSettingsData = {
    global: { soundId: null, volume: 80, muted: false },
    workspace: {},
    sources: {},
  };
  importedSounds: string[] = [];

  async notifications(workspace: string, action: NotificationAction): Promise<NotificationStatus> {
    this.calls.push(`notifications:${workspace}:${action.kind}`);
    await this.failIf('notifications');
    if (workspace !== this.index.active) throw new Error('stale_workspace');
    const status: NotificationStatus = this.notificationStore.get(workspace) ?? {
      workspace, links: {}, pending: 0, delivery: 'ready', web: SOCIAL_ORDER.map(() => 'notLoaded'),
      preferences: { enabled: false, mailSync: false, quiet: null, muted: [], web: SOCIAL_ORDER.map(() => 'unset') },
    };
    const events = this.notificationEvents.get(workspace) ?? [];
    let preview: PreviewAudio | null = null;
    if (action.kind === 'save') status.preferences = clone(action.preferences);
    if (action.kind === 'test') status.delivery = 'simulated';
    if (action.kind === 'setEventsRead') {
      for (const ev of events) {
        if (action.eventIds.includes(ev.id)) ev.unread = action.unread;
      }
    }
    if (action.kind === 'setSourceMuted') {
      status.preferences.muted = status.preferences.muted.filter((s) => s !== action.source);
      if (action.muted) status.preferences.muted.push(action.source);
    }
    if (action.kind === 'dismissEvents') {
      for (const ev of events) {
        if (action.eventIds.includes(ev.id)) {
          ev.state = 'dismissed';
          ev.unread = false;
        }
      }
    }
    if (action.kind === 'resolveConflict') {
      if (!action.confirmed) throw new Error('confirmation_required');
      status.links[action.accountId] = 'online';
    }
    if (action.kind === 'mailAction') {
      if (
        (action.action === 'moveMessages' ||
          action.action === 'archiveMessages' ||
          action.action === 'deleteMessages') &&
        !action.confirmed
      ) {
        throw new Error('confirmation_required');
      }
      if (action.action === 'moveMessages' && !action.targetFolder?.trim()) {
        throw new Error('invalid_target_folder');
      }
      for (const id of action.eventIds) {
        const ev = events.find((item) => item.id === id && item.state !== 'dismissed');
        if (!ev || ev.origin.source !== 'mail') throw new Error('mail_action_not_allowed');
        if (
          action.action === 'moveMessages' ||
          action.action === 'archiveMessages' ||
          action.action === 'deleteMessages'
        ) {
          ev.state = 'dismissed';
          ev.unread = false;
        }
      }
    }
    if (action.kind === 'saveSoundSettings') {
      this.soundSettings = clone(action.settings);
    }
    if (action.kind === 'importAudio') {
      const lower = action.fileName.toLowerCase();
      if (action.fileName.includes('..') || /[\\/\0]/.test(action.fileName)) {
        throw new Error('invalid_audio_path');
      }
      if (!lower.endsWith('.wav') && !lower.endsWith('.mp3')) {
        throw new Error('unsupported_audio_extension');
      }
      const id = `00000000-0000-4000-8000-${String(this.importedSounds.length + 1).padStart(12, '0')}.${lower.endsWith('.wav') ? 'wav' : 'mp3'}`;
      this.importedSounds.push(id);
    }
    if (action.kind === 'previewSound') {
      const base = this.soundSettings.global;
      const wsRule = this.soundSettings.workspace[workspace];
      const srcRule = this.soundSettings.sources[action.source];
      const effective = {
        soundId: srcRule?.soundId ?? wsRule?.soundId ?? base.soundId ?? 'system',
        volume: srcRule?.volume ?? wsRule?.volume ?? base.volume,
        muted: srcRule?.muted ?? wsRule?.muted ?? base.muted,
      };
      preview = {
        skipped: effective.muted || effective.volume === 0,
        soundId: effective.soundId,
        volume: effective.volume,
        mime: null,
        dataBase64: null,
      };
    }
    this.notificationEvents.set(workspace, events);
    this.notificationStore.set(workspace, status);
    return clone({
      ...status,
      events: events.filter((ev) => ev.state !== 'dismissed'),
      accounts: this.mailStore.get(workspace) ?? [],
      capabilities: this.mailCapabilities.get(workspace) ?? {},
      soundSettings: this.soundSettings,
      importedSounds: this.importedSounds,
      preview,
    });
  }
  copiedText: string | undefined;

  async mailAccounts(workspace: string, action: MailAccountAction): Promise<MailAccountsState> {
    this.calls.push(`mail_accounts:${workspace}:${action.kind}`);
    await this.failIf('mailAccounts');
    if (workspace !== this.index.active) throw new Error('stale_workspace');
    const list = this.mailStore.get(workspace) ?? [];
    if (action.kind === 'list') {
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (action.kind === 'discover') {
      return {
        workspace,
        accounts: clone(list),
        discovery: {
          domain: action.domain.trim().toLowerCase(),
          imap: [
            { host: `imap.${action.domain.trim().toLowerCase()}`, port: 993, tls: 'implicit', auth: 'appPassword' },
          ],
          smtp: [
            { host: `smtp.${action.domain.trim().toLowerCase()}`, port: 465, tls: 'implicit', auth: 'appPassword' },
          ],
        },
        testResult: null,
      };
    }
    if (action.kind === 'testConnection') {
      return {
        workspace,
        accounts: clone(list),
        discovery: null,
        testResult: {
          imapOk: true,
          smtpOk: Boolean(action.smtp),
          capabilities: {
            read: true,
            idle: true,
            incrementalSync: true,
            markRead: false,
            star: false,
            moveMessages: false,
            archiveMessages: false,
            deleteMessages: false,
            smtpSubmission: Boolean(action.smtp),
          },
          error: null,
        },
      };
    }
    if (action.kind === 'addStandard') {
      this.mailCounter += 1;
      const account: MailAccount = {
        scope: { workspaceId: workspace, accountId: `10000000-0000-4000-8000-${String(this.mailCounter).padStart(12, '0')}` },
        displayName: action.displayName.trim(),
        address: action.address.trim(),
        connection: { mode: 'standard', imap: action.imap, smtp: action.smtp },
        createdAtMs: Date.now(),
        bridge: action.bridge ?? null,
      };
      list.push(account);
      this.mailStore.set(workspace, list);
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (action.kind === 'oauthStart') {
      this.mailCounter += 1;
      const account: MailAccount = {
        scope: { workspaceId: workspace, accountId: `30000000-0000-4000-8000-${String(this.mailCounter).padStart(12, '0')}` },
        displayName: action.displayName.trim(),
        address: action.address.trim(),
        connection: { mode: 'standard', imap: action.imap, smtp: action.smtp },
        createdAtMs: Date.now(),
        oauth: action.oauth,
        bridge: action.bridge ?? null,
      };
      list.push(account);
      this.mailStore.set(workspace, list);
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (action.kind === 'oauthReauthorize') {
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (action.kind === 'addWeb') {
      this.mailCounter += 1;
      const account: MailAccount = {
        scope: { workspaceId: workspace, accountId: `20000000-0000-4000-8000-${String(this.mailCounter).padStart(12, '0')}` },
        displayName: action.displayName.trim(),
        address: action.address.trim(),
        connection: { mode: 'web', url: action.webmailUrl.trim() },
        createdAtMs: Date.now(),
      };
      list.push(account);
      this.mailStore.set(workspace, list);
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (action.kind === 'openWebmail') {
      const found = list.find((item) => item.scope.accountId === action.accountId);
      if (!found || found.connection.mode !== 'web' || !found.connection.url) {
        throw new Error('invalid_webmail_url');
      }
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (action.kind === 'listPresets') {
      const gmail = (action.address ?? '').trim().toLowerCase().endsWith('@gmail.com');
      return {
        workspace,
        accounts: clone(list),
        discovery: null,
        testResult: null,
        presets: gmail
          ? [
              {
                id: 'gmail',
                domains: ['gmail.com'],
                imap: { host: 'imap.gmail.com', port: 993, tls: 'implicit', auth: 'oauth' },
                smtp: { host: 'smtp.gmail.com', port: 465, tls: 'implicit', auth: 'oauth' },
                oauthSupported: true,
                credentialHint: '请填写服务商生成的授权码或应用专用密码。',
              },
            ]
          : [],
      };
    }
    if (action.kind === 'updateCredentials') {
      return { workspace, accounts: clone(list), discovery: null, testResult: null };
    }
    if (!action.confirmed) throw new Error('confirm_delete_required');
    const next = list.filter((item) => item.scope.accountId !== action.accountId);
    this.mailStore.set(workspace, next);
    return { workspace, accounts: clone(next), discovery: null, testResult: null };
  }

  async snippets(workspace: string, action: SnippetAction): Promise<SnippetState> {
    this.calls.push(`snippets:${workspace}:${action.kind}`);
    await this.failIf('snippets');
    if (this.failSnippetKinds.includes(action.kind)) throw new Error('mock snippets failed');
    if (workspace !== this.index.active) throw new Error('stale_workspace');
    const space = this.space(workspace);
    const list = this.snippetStore.get(workspace) ?? [];
    if (action.kind === 'list') {
      return { workspace, workspaceName: space.name, snippets: clone(list) };
    }
    if (action.kind === 'create') {
      if (this.failSnippetCreate) throw this.failSnippetCreate;
      this.snippetCounter += 1;
      list.push({
        id: `snippet-${this.snippetCounter}`,
        title: action.title.trim(),
        content: action.content,
      });
    } else if (action.kind === 'update') {
      const item = list.find((snippet) => snippet.id === action.id);
      if (!item) throw new Error('snippet_not_found');
      item.title = action.title.trim();
      item.content = action.content;
    } else if (action.kind === 'delete') {
      const index = list.findIndex((snippet) => snippet.id === action.id);
      if (index < 0) throw new Error('snippet_not_found');
      list.splice(index, 1);
    }
    this.snippetStore.set(workspace, list);
    return { workspace, workspaceName: space.name, snippets: clone(list) };
  }

  async copyText(text: string) {
    this.calls.push('copy_text');
    await this.failIf('copyText');
    if (this.failSnippetKinds.includes('copy')) throw new Error('mock copy failed');
    this.copiedText = text;
  }

  failSnippetKinds: (SnippetAction['kind'] | 'copy')[] = [];
  failSnippetCreate: string | undefined;

  private languages(): Languages {
    return this.preferences.languages ?? { ui: 'zhHans', web: 'interface' };
  }

  private effective(space: Workspace, site: SiteId, languages: Languages): string | null {
    let value: string | undefined =
      space.overrides[SITE_ORDER.indexOf(site)] ?? languages.web;
    if (value === 'siteDefault') return null;
    if (value === 'interface') value = languages.ui;
    if (value === 'system') return `system:${typeof navigator === 'undefined' ? 'en' : navigator.language}`;
    return value ?? 'zhHans';
  }

  private ensureApplied() {
    for (const space of this.index.spaces) {
      if (!this.applied.has(space.id)) {
        this.applied.set(
          space.id,
          SITE_ORDER.map((site) => this.effective(space, site, this.startupLanguages)),
        );
      }
    }
  }

  private affectedFor(
    space: Workspace,
    languages: Languages,
    only?: SiteId,
  ): SiteId[] {
    this.ensureApplied();
    const applied = this.applied.get(space.id)!;
    return SITE_ORDER.filter(
      (site) =>
        (!only || site === only) &&
        applied[SITE_ORDER.indexOf(site)] !== this.effective(space, site, languages),
    );
  }

  private pending(space: Workspace): SiteId[] {
    return this.affectedFor(space, this.languages());
  }

  private state(affected: SiteId[] = [], reloadFailed: SiteId[] = []): WorkspaceState {
    this.ensureApplied();
    const active = this.index.spaces.find((space) => space.id === this.index.active)!;
    return clone({
      index: this.index,
      languages: this.languages(),
      affected,
      pending: this.pending(active),
      reloadFailed,
    });
  }

  private async failIf(method: keyof AppBridge) {
    if (this.fail[method]) throw new Error(`mock ${method} failed`);
  }

  private emit(snapshot: Snapshot) {
    const space = this.space();
    snapshot.deck = {
      split: space.split, collapsed: false, focus: space.focus, ratio: space.ratioPercent,
      panes: (space.split ? [space.left, space.right] : [space.left]).map((site) => ({
        site, phase: snapshot.target === site ? snapshot.phase : 'ready', host: HOSTS[site],
        canBack: false, canForward: false,
      })),
    };
    this.snapshot = snapshot;
    this.listener?.(snapshot);
  }

  /** Simulate a later Rust snapshot without a user action. */
  push(overrides: Partial<Snapshot>) {
    this.emit({ ...this.snapshot, ...overrides });
  }

  space(id = this.index.active): Workspace {
    return this.index.spaces.find((space) => space.id === id)!;
  }

  async connect(onSnapshot: (snapshot: Snapshot) => void) {
    this.calls.push('connect');
    this.listener = onSnapshot;
    await this.failIf('connect');
    this.startupLanguages = { ...this.languages() };
    this.emit(this.snapshot);
    return clone(this.preferences);
  }

  async selectSite(site: SiteId) {
    this.calls.push(`select_site:${site}`);
    await this.failIf('selectSite');
    const active = this.space();
    active.lastSite = site;
    if (!active.split) { active.left = site; active.focus = 'left'; }
    else if (active.left === site) active.focus = 'left';
    else if (active.right === site) active.focus = 'right';
    else active[active.focus] = site;
    this.emit({
      ...this.snapshot,
      workspace: active.id,
      panel: 'rail',
      active: site,
      target: site,
      phase: 'ready',
      host: HOSTS[site],
    });
  }

  deck: AppBridge['deck'] = async (workspace, active, action) => {
    this.calls.push(`deck:${workspace}:${active}:${action.kind}`);
    await this.failIf('deck');
    const space = this.space();
    if (workspace !== space.id || this.snapshot.active !== active) throw new Error('stale_deck');
    switch (action.kind) {
      case 'split': space.split = true; space.right = action.site; space.ratioPercent = 50; break;
      case 'focus': space.focus = space.left === action.site ? 'left' : 'right'; break;
      case 'ratio': space.ratioPercent = action.value; break;
      case 'swap':
        [space.left, space.right] = [space.right, space.left];
        space.focus = space.focus === 'left' ? 'right' : 'left'; break;
      case 'single': space.split = false; space.left = active ?? space.left; space.focus = 'left'; break;
      case 'retry': return this.retrySite(action.site);
    }
    const site = space[space.focus];
    this.push({active: site, target: site, host: HOSTS[site]});
  };

  async retrySite(site: SiteId) {
    this.calls.push(`retry_site:${site}`);
    await this.failIf('retrySite');
    this.emit({
      ...this.snapshot,
      active: null,
      target: site,
      phase: 'creating',
      host: '',
      blocked: null,
    });
  }

  async openSettings() {
    this.calls.push('open_settings');
    await this.failIf('openSettings');
    this.emit({ ...this.snapshot, panel: 'settings' });
  }

  async closeSettings() {
    this.calls.push('close_settings');
    await this.failIf('closeSettings');
    this.emit({ ...this.snapshot, panel: 'rail' });
  }

  async openMail() {
    this.calls.push('open_mail');
    await this.failIf('openMail');
    this.emit({ ...this.snapshot, panel: 'mail' });
  }

  async closeMail() {
    this.calls.push('close_mail');
    await this.failIf('closeMail');
    this.emit({ ...this.snapshot, panel: 'rail' });
  }

  async mailWorkspace(workspace: string, action: MailWorkspaceAction): Promise<MailWorkspaceResponse> {
    this.calls.push(`mail_workspace:${workspace}:${action.kind}`);
    await this.failIf('mailWorkspace');
    if (workspace !== this.index.active) throw new Error('stale_workspace');
    const accountId = 'accountId' in action ? action.accountId : null;
    const folder = 'folder' in action ? action.folder : null;
    const messageKey = accountId && folder ? `${workspace}:${accountId}:${folder}` : '';
    const list = messageKey ? (this.mailMessages.get(messageKey) ?? []) : [];
    let body: MailBody | null = null;
    if (action.kind === 'readMessage' && accountId) {
      body =
        clone(
          this.mailBodies.get(
            `${workspace}:${accountId}:${action.remoteId.folder}:${action.remoteId.uidValidity}:${action.remoteId.uid}`,
          ) ?? null,
        );
    }
    return {
      workspace,
      accountId,
      folder,
      folders: action.kind === 'listFolders'
        ? [
            { name: 'INBOX', delimiter: '/', specialUse: null, selectable: true },
            { name: 'Archive', delimiter: '/', specialUse: null, selectable: true },
          ]
        : null,
      messages: action.kind === 'listMessages' || action.kind === 'syncFolder' ? clone(list) : null,
      hasMore: action.kind === 'syncFolder' ? false : null,
      body,
      embeddedWebmailAccountId: action.kind === 'openEmbeddedWebmail' ? action.accountId : null,
      capabilities: accountId ? (this.mailCapabilities.get(workspace)?.[accountId] ?? null) : null,
    };
  }

  async openExternalLink(url: string) {
    this.calls.push(`open_external_link:${url}`);
    await this.failIf('openExternalLink');
  }

  async getPreferences(): Promise<Preferences> {
    this.calls.push('get_preferences');
    await this.failIf('getPreferences');
    return clone(this.preferences);
  }

  async savePreferences(preferences: Preferences): Promise<Preferences> {
    this.calls.push(`save_preferences:${preferences.theme}`);
    await this.failIf('savePreferences');
    this.preferences = { ...this.preferences, theme: preferences.theme };
    return clone(this.preferences);
  }

  async workspace(action: WorkspaceAction): Promise<WorkspaceState> {
    const suffix = 'apply' in action ? `:${action.apply}` : '';
    this.calls.push(`workspace:${action.kind}${suffix}`);
    await this.failIf('workspace');
    if (this.failWorkspaceKinds.includes(action.kind)) {
      throw new Error(`mock workspace ${action.kind} failed`);
    }
    this.ensureApplied();

    if (action.kind === 'list') return this.state();

    if (action.kind === 'autoRelease' || action.kind === 'releaseBackground') {
      if (action.id !== this.index.active || this.snapshot.panel !== 'settings') throw new Error('stale_workspace');
      if (action.kind === 'autoRelease') this.space().autoRelease = action.enabled;
      return { ...this.state(), released: [], retained: [] };
    }

    if (action.kind === 'create') {
      this.workspaceCounter += 1;
      const id = `space-${this.workspaceCounter}`;
      this.index.spaces.push({
        id,
        name: action.name.trim(),
        archived: false,
        lastSite: 'whatsapp',
        split: false,
        left: 'whatsapp',
        right: 'instagram',
        focus: 'left',
        ratioPercent: 50,
        overrides: emptyOverrides(),
      });
      this.applied.set(
        id,
        SITE_ORDER.map((site) => this.effective(this.space(id), site, this.startupLanguages)),
      );
      return this.state();
    }

    if (action.kind === 'rename') {
      this.space(action.id).name = action.name.trim();
      return this.state();
    }

    if (action.kind === 'archive') {
      const space = this.space(action.id);
      if (space.id === 'default' || space.id === this.index.active) {
        throw new Error('invalid_workspace_action');
      }
      space.archived = true;
      return this.state();
    }

    if (action.kind === 'restore') {
      this.space(action.id).archived = false;
      return this.state();
    }

    if (action.kind === 'switch') {
      if (action.from !== this.index.active) throw new Error('stale_workspace');
      if (!action.confirmed) throw new Error('confirm_unsaved_changes');
      const target = this.space(action.id);
      if (target.archived) throw new Error('archived');
      this.index.active = target.id;
      this.emit({
        ...this.snapshot,
        workspace: target.id,
        panel: this.snapshot.panel,
        active: target.lastSite,
        target: target.lastSite,
        phase: 'ready',
        host: HOSTS[target.lastSite],
        blocked: null,
        saved: true,
      });
      return this.state();
    }

    if (action.kind === 'languages') {
      const active = this.space();
      const affected = this.affectedFor(active, action.languages);
      if (action.apply === 'preview') return this.state(affected);
      const previous = this.languages();
      this.preferences.languages = clone(action.languages);
      const reloadFailed: SiteId[] = [];
      if (action.apply === 'reloadNow') {
        const current = { ...previous, ...action.languages };
        for (const space of this.index.spaces) {
          const applied = this.applied.get(space.id)!;
          SITE_ORDER.forEach((site, i) => {
            if (space.id === active.id && this.reloadFailures.includes(site)) {
              reloadFailed.push(site);
              return;
            }
            applied[i] = this.effective(space, site, current);
          });
        }
        this.startupLanguages = { ...current };
      }
      return this.state(affected, reloadFailed);
    }

    if (action.kind !== 'override') throw new Error('unsupported workspace action');
    // Single-site exception for the active workspace only.
    if (action.id !== this.index.active) throw new Error('stale_workspace');
    const next = clone(this.index);
    const space = next.spaces.find((item) => item.id === action.id)!;
    space.overrides[SITE_ORDER.indexOf(action.site)] = action.value;
    const affected = this.affectedFor(space, this.languages(), action.site);
    if (action.apply === 'preview') return this.state(affected);
    this.index = next;
    const reloadFailed: SiteId[] = [];
    if (action.apply === 'reloadNow') {
      const applied = this.applied.get(action.id)!;
      if (this.reloadFailures.includes(action.site)) {
        reloadFailed.push(action.site);
      } else {
        applied[SITE_ORDER.indexOf(action.site)] = this.effective(
          space,
          action.site,
          this.languages(),
        );
      }
    }
    return this.state(affected, reloadFailed);
  }
}
