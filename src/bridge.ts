import { Channel, invoke } from '@tauri-apps/api/core';
import type { Preferences, SiteId, Snapshot } from './model';

export interface AppBridge {
  connect(onSnapshot: (snapshot: Snapshot) => void): Promise<Preferences>;
  selectSite(site: SiteId): Promise<void>;
  retrySite(site: SiteId): Promise<void>;
  openSettings(): Promise<void>;
  closeSettings(): Promise<void>;
  getPreferences(): Promise<Preferences>;
  savePreferences(preferences: Preferences): Promise<Preferences>;
}

/** The only layer that knows about Tauri commands. */
export const tauriBridge: AppBridge = {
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
  getPreferences() {
    return invoke<Preferences>('get_preferences');
  },
  savePreferences(preferences) {
    return invoke<Preferences>('save_preferences', { preferences });
  },
};
