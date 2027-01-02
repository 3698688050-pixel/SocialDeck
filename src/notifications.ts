import { SOCIAL_ORDER, type SocialSite, type WorkspaceId } from './model';
import type {
  MailAccount,
  MailAccountId,
  MailCapabilities,
  MailMessageAction,
  NotificationEvent,
} from './mail';

export type Source = SocialSite | 'mail' | 'application';
export const NOTIFICATION_SOURCES: readonly Source[] = ['mail', 'application', ...SOCIAL_ORDER];
export type Permission = 'unset' | 'allow' | 'deny' | 'revoked';
export type WebState = 'notLoaded' | 'unavailable' | 'waiting' | 'requested' | 'granted'
  | 'denied' | 'revoked' | 'received' | 'noIdentity';
export type LinkState = 'connecting' | 'syncing' | 'online' | 'polling' | 'disconnected'
  | 'reauthorize' | 'failed' | 'conflict';
export interface SoundRule {
  soundId: string | null;
  volume: number;
  muted: boolean;
}
export interface SoundSettingsData {
  global: SoundRule;
  workspace: Record<string, SoundRule>;
  sources: Partial<Record<Source, SoundRule>>;
}
export interface PreviewAudio {
  skipped: boolean;
  soundId: string;
  volume: number;
  mime: string | null;
  dataBase64: string | null;
}
export interface NotificationPreferences {
  enabled: boolean;
  mailSync: boolean;
  quiet: [number, number] | null;
  muted: Source[];
  /** One decision per site in SOCIAL_ORDER. */
  web: Permission[];
}
export interface NotificationStatus {
  workspace: WorkspaceId;
  preferences: NotificationPreferences;
  web: WebState[];
  links: Record<string, LinkState>;
  delivery: 'ready' | 'accepted' | 'blocked' | 'retrying' | 'unavailable' | 'muted' | 'simulated';
  pending: number;
  events?: NotificationEvent[];
  accounts?: MailAccount[];
  capabilities?: Record<string, MailCapabilities>;
  soundSettings?: SoundSettingsData;
  importedSounds?: string[];
  preview?: PreviewAudio | null;
}
export type NotificationAction =
  | { kind: 'status' | 'test' | 'reconnect' | 'listEvents' }
  | { kind: 'save'; preferences: NotificationPreferences }
  | { kind: 'setEventsRead'; eventIds: string[]; unread: boolean }
  | { kind: 'setSourceMuted'; source: Source; muted: boolean }
  | { kind: 'dismissEvents'; eventIds: string[] }
  | { kind: 'resolveConflict'; accountId: MailAccountId; folder: string; confirmed: boolean }
  | {
      kind: 'mailAction';
      eventIds: string[];
      action: MailMessageAction;
      targetFolder?: string | null;
      confirmed: boolean;
    }
  | { kind: 'saveSoundSettings'; settings: SoundSettingsData }
  | { kind: 'importAudio'; fileName: string; bytesBase64: string }
  | { kind: 'previewSound'; source: Source };
