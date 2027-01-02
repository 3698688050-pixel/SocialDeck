import { Channel, invoke } from '@tauri-apps/api/core';
import type { DeckAction, Preferences, SiteId, SnippetAction, SnippetState, Snapshot, WorkspaceAction, WorkspaceId, WorkspaceState } from './model';
import type { MailAccountAction, MailAccountsState, MailWorkspaceAction, MailWorkspaceResponse } from './mail';
import type { NotificationAction, NotificationStatus } from './notifications';

export interface AppBridge {
  deck(workspace: WorkspaceId, active: SiteId | null, action: DeckAction): Promise<void>;
  workspace(action: WorkspaceAction): Promise<WorkspaceState>;
  snippets(workspace: WorkspaceId, action: SnippetAction): Promise<SnippetState>;
  mailAccounts(workspace: WorkspaceId, action: MailAccountAction): Promise<MailAccountsState>;
  mailWorkspace(workspace: WorkspaceId, action: MailWorkspaceAction): Promise<MailWorkspaceResponse>;
  notifications(workspace: WorkspaceId, action: NotificationAction): Promise<NotificationStatus>;
  /** Writes only the provided snippet text. Does not read the clipboard. */
  copyText(text: string): Promise<void>;
  connect(onSnapshot: (snapshot: Snapshot) => void): Promise<Preferences>;
  selectSite(site: SiteId): Promise<void>;
  retrySite(site: SiteId): Promise<void>;
  openSettings(): Promise<void>;
  closeSettings(): Promise<void>;
  openMail(waitForView?: boolean): Promise<void>;
  closeMail(): Promise<void>;
  openExternalLink(url: string): Promise<void>;
  getPreferences(): Promise<Preferences>;
  /** Theme only. Use workspace({ kind: 'languages', ... }) for language changes. */
  savePreferences(preferences: Pick<Preferences, 'theme'>): Promise<Preferences>;
}

/** The only layer that knows about Tauri commands. */
export const tauriBridge: AppBridge = {
  deck(workspace, active, action) {
    return invoke<void>('deck_action', { workspace, active, action });
  },
  workspace(action) {
    return invoke<WorkspaceState>('workspace_action', { action });
  },
  snippets(workspace, action) {
    return invoke<SnippetState>('snippets_action', { workspace, action });
  },
  mailAccounts(workspace, action) {
    return invoke<MailAccountsState>('mail_accounts_action', { workspace, action });
  },
  mailWorkspace(workspace, action) {
    return invoke<MailWorkspaceResponse>('mail_workspace_action', { workspace, action });
  },
  notifications(workspace, action) {
    return invoke<NotificationStatus>('notification_action', { workspace, action });
  },
  copyText(text) {
    return invoke<void>('copy_text', { text });
  },
  connect(onSnapshot) {
    const updates = new Channel<Snapshot>();
    updates.onmessage = onSnapshot;
    return invoke<Preferences>('connect', { updates });
  },
  selectSite(site) {
    return invoke<void>('select_site', { site });
  },
  retrySite(site) {
    return invoke<void>('retry_site', { site });
  },
  openSettings() {
    return invoke<void>('open_settings');
  },
  closeSettings() {
    return invoke<void>('close_settings');
  },
  openMail(waitForView = false) {
    return invoke<void>('open_mail', { waitForView });
  },
  closeMail() {
    return invoke<void>('close_mail');
  },
  openExternalLink(url) {
    return invoke<void>('open_external_link', { url });
  },
  getPreferences() {
    return invoke<Preferences>('get_preferences');
  },
  savePreferences(preferences) {
    return invoke<Preferences>('save_preferences', { preferences });
  },
};
