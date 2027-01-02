/** Wire types for the local shell. No credential values, paths or send command. */
import type { SocialSite, WorkspaceId } from './model';

export type MailAccountId = string;
export interface AccountScope {
  readonly workspaceId: WorkspaceId;
  readonly accountId: MailAccountId;
}
export type TlsMode = 'implicit' | 'startTls';
export type MailAuthMethod = 'password' | 'appPassword' | 'oauth' | 'accessToken';
export type MailProviderPresetId = 'qq' | 'netEase163' | 'netEase126' | 'netEaseYeah'
  | 'gmail' | 'outlook' | 'iCloud' | 'yahoo' | 'tencentEnterprise' | 'alibabaEnterprise' | 'custom';
export interface MailEndpoint {
  host: string;
  port: number;
  tls: TlsMode;
  auth: MailAuthMethod;
}
export interface OAuthClientConfig {
  authorizationEndpoint: string;
  tokenEndpoint: string;
  clientId: string;
  scope: string;
}
export interface BridgeConfig {
  host: string;
  certificateSha256: string;
}
export type MailConnection =
  | { mode: 'web'; url?: string | null }
  | { mode: 'standard'; imap: MailEndpoint; smtp: MailEndpoint | null }
  | { mode: 'officialAuthorization'; provider: string };
export interface MailAccount {
  readonly scope: AccountScope;
  displayName: string;
  address: string;
  connection: MailConnection;
  createdAtMs: number;
  oauth?: OAuthClientConfig | null;
  bridge?: BridgeConfig | null;
}
export interface MailCapabilities {
  read: boolean;
  idle: boolean;
  incrementalSync: boolean;
  markRead: boolean;
  star: boolean;
  moveMessages: boolean;
  archiveMessages: boolean;
  deleteMessages: boolean;
  smtpSubmission: boolean;
}
export interface RemoteMessageId { folder: string; uidValidity: number; uid: number }
export interface MailFolder {
  name: string;
  delimiter: string | null;
  specialUse: string | null;
  selectable: boolean;
}
export interface MailBody {
  scope: AccountScope;
  remoteId: RemoteMessageId;
  subject: string | null;
  sender: string | null;
  receivedAtMs: number;
  text: string | null;
  sanitizedHtml: string | null;
  blockedRemoteImages: number;
  remoteImagesAllowed: boolean;
  truncated: boolean;
  rawBytes: number;
}
export type NotificationState = 'pending' | 'shown' | 'dismissed' | 'muted';
export interface MailMessage {
  scope: AccountScope;
  remoteId: RemoteMessageId;
  subject: string | null;
  sender: string | null;
  receivedAtMs: number;
  flags: { seen: boolean; flagged: boolean; answered: boolean; deleted: boolean };
  notificationState: NotificationState;
}
export interface NotificationEvent {
  id: string;
  workspaceId: WorkspaceId;
  origin:
    | { source: 'mail'; accountId: MailAccountId; remoteId: RemoteMessageId }
    | { source: 'social'; platform: SocialSite; eventId: string }
    | { source: 'application'; accountId: MailAccountId | null; eventId: string };
  kind: 'newMail' | 'connectionChanged' | 'syncFailed' | 'reauthorizationRequired'
    | 'webNotification' | 'webNotificationPermission' | 'localTask';
  title: string;
  sender: string | null;
  occurredAtMs: number;
  unread: boolean;
  state: NotificationState;
}
export type MailError = 'invalid_configuration' | 'insecure_transport' | 'certificate_mismatch'
  | 'authentication_failed' | 'server_unavailable' | 'server_capability_missing' | 'sync_conflict'
  | 'credential_store' | 'idle_disconnected' | 'operation_failed' | 'unsupported' | 'cancelled'
  | 'reauthorization_required';

export type MailMessageAction =
  | 'markRead'
  | 'markUnread'
  | 'star'
  | 'unstar'
  | 'moveMessages'
  | 'archiveMessages'
  | 'deleteMessages';

export type MailAccountAction =
  | { kind: 'list' }
  | { kind: 'listPresets'; address?: string | null }
  | { kind: 'discover'; domain: string }
  | {
      kind: 'testConnection';
      address: string;
      login: string;
      imap: MailEndpoint;
      smtp: MailEndpoint | null;
      password: string;
      bridge?: BridgeConfig | null;
    }
  | {
      kind: 'updateCredentials';
      accountId: MailAccountId;
      login?: string | null;
      credentialKind: 'password' | 'appPassword' | 'accessToken';
      secret: string;
    }
  | {
      kind: 'addStandard';
      displayName: string;
      address: string;
      login: string;
      imap: MailEndpoint;
      smtp: MailEndpoint | null;
      password: string;
      bridge?: BridgeConfig | null;
    }
  | {
      kind: 'oauthStart';
      displayName: string;
      address: string;
      login: string;
      imap: MailEndpoint;
      smtp: MailEndpoint | null;
      oauth: OAuthClientConfig;
      bridge?: BridgeConfig | null;
    }
  | {
      kind: 'oauthReauthorize';
      accountId: MailAccountId;
    }
  | {
      kind: 'addWeb';
      displayName: string;
      address: string;
      webmailUrl: string;
    }
  | {
      kind: 'openWebmail';
      accountId: MailAccountId;
    }
  | {
      kind: 'delete';
      accountId: MailAccountId;
      confirmed: boolean;
    };

export type MailWorkspaceAction =
  | { kind: 'listFolders'; accountId: MailAccountId }
  | { kind: 'syncFolder'; accountId: MailAccountId; folder: string; limit?: number | null }
  | { kind: 'listMessages'; accountId: MailAccountId; folder: string; limit?: number | null; offset?: number | null }
  | { kind: 'readMessage'; accountId: MailAccountId; remoteId: RemoteMessageId; allowRemoteImages?: boolean }
  | {
      kind: 'applyMessageAction';
      accountId: MailAccountId;
      remoteId: RemoteMessageId;
      action: MailMessageAction;
      targetFolder?: string | null;
      confirmed: boolean;
    }
  | { kind: 'openEmbeddedWebmail'; accountId: MailAccountId; topBarPx?: number | null }
  | { kind: 'closeEmbeddedWebmail' }
  | { kind: 'detachWebmail'; accountId: MailAccountId };

export interface MailWorkspaceResponse {
  workspace: WorkspaceId;
  accountId: MailAccountId | null;
  folder: string | null;
  folders: MailFolder[] | null;
  messages: MailMessage[] | null;
  hasMore: boolean | null;
  body: MailBody | null;
  embeddedWebmailAccountId: MailAccountId | null;
  capabilities?: MailCapabilities | null;
}

export interface MailDiscoveryResult {
  domain: string;
  imap: MailEndpoint[];
  smtp: MailEndpoint[];
}

export interface MailTestResult {
  imapOk: boolean;
  smtpOk: boolean;
  capabilities: MailCapabilities;
  error: MailError | null;
}

export interface MailAccountsState {
  workspace: WorkspaceId;
  accounts: MailAccount[];
  discovery: MailDiscoveryResult | null;
  testResult: MailTestResult | null;
  presets?: Array<{
    id: MailProviderPresetId;
    domains: string[];
    imap: MailEndpoint;
    smtp: MailEndpoint;
    oauthSupported: boolean;
    credentialHint: string;
  }>;
}

/** Display hint only. Rust rechecks scope, capabilities and confirmation before a mutation. */
export function canManageMail(
  event: NotificationEvent, account: MailAccount, caps: MailCapabilities | null,
  action: keyof Pick<MailCapabilities, 'markRead' | 'star' | 'moveMessages' | 'archiveMessages' | 'deleteMessages'>,
): boolean {
  return event.origin.source === 'mail' && account.connection.mode !== 'web'
    && event.workspaceId === account.scope.workspaceId && event.origin.accountId === account.scope.accountId
    && caps?.[action] === true;
}
