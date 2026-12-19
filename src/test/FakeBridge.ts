import type { AppBridge } from '../bridge';
import type { Preferences, SiteId, Snapshot } from '../model';

const HOSTS: Record<SiteId, string> = {
  whatsapp: 'web.whatsapp.com',
  x: 'x.com',
  instagram: 'www.instagram.com',
  telegram: 'web.telegram.org',
};

export class FakeBridge implements AppBridge {
  calls: string[] = [];
  fail: Partial<Record<keyof AppBridge, boolean>> = {};
  preferences: Preferences = { theme: 'dark' };
  snapshot: Snapshot = {
    active: 'whatsapp',
    target: 'whatsapp',
    phase: 'ready',
    host: HOSTS.whatsapp,
    blocked: null,
    saved: true,
    panel: 'rail',
  };
  private listener: ((snapshot: Snapshot) => void) | undefined;

  private async failIf(method: keyof AppBridge) {
    if (this.fail[method]) throw new Error(`mock ${method} failed`);
  }

  private emit(snapshot: Snapshot) {
    this.snapshot = snapshot;
    this.listener?.(snapshot);
  }

  /** Simulate a later Rust snapshot without a user action. */
  push(overrides: Partial<Snapshot>) {
    this.emit({ ...this.snapshot, ...overrides });
  }

  async connect(onSnapshot: (snapshot: Snapshot) => void) {
    this.calls.push('connect');
    this.listener = onSnapshot;
    await this.failIf('connect');
    this.emit(this.snapshot);
    return { ...this.preferences };
  }

  async selectSite(site: SiteId) {
    this.calls.push(`select_site:${site}`);
    await this.failIf('selectSite');
    this.emit({
      ...this.snapshot,
      panel: 'rail',
      active: site,
      target: site,
      phase: 'ready',
      host: HOSTS[site],
    });
  }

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

  async getPreferences(): Promise<Preferences> {
    this.calls.push('get_preferences');
    await this.failIf('getPreferences');
    return { ...this.preferences };
  }

  async savePreferences(preferences: Preferences): Promise<Preferences> {
    this.calls.push(`save_preferences:${preferences.theme}`);
    await this.failIf('savePreferences');
    this.preferences = { ...preferences };
    return { ...this.preferences };
  }
}
