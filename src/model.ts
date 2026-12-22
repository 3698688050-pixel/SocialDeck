export type SiteId = 'whatsapp' | 'x' | 'instagram' | 'telegram';

export type Phase =
  | 'creating'
  | 'loading'
  | 'partial'
  | 'ready'
  | 'failed'
  | 'crashed'
  | 'unresponsive'
  | 'timeout'
  | 'storage'
  | 'display';

export type Panel = 'rail' | 'settings' | 'mail';
export type Theme = 'system' | 'light' | 'dark';

export interface DeckState {
  split: boolean;
  collapsed: boolean;
  focus: 'left' | 'right';
  ratio: number;
  panes: {site: SiteId; phase: Phase; host: string; canBack: boolean; canForward: boolean}[];
}
export type DeckAction =
  | {kind: 'split'; site: SiteId}
  | {kind: 'focus' | 'retry'; site: SiteId}
  | {kind: 'swap' | 'single' | 'back' | 'forward' | 'reload' | 'home'}
  | {kind: 'ratio'; value: number};

export interface Snapshot {
  glass_transition?: 'off' | 'shell-backdrop' | 'native-overlay' | 'liquid-glass';
  mail_entry_mode?: 'workspace' | 'gmail-primary';
  deck: DeckState;
  workspace: WorkspaceId;
  active: SiteId | null;
  target: SiteId;
  phase: Phase;
  host: string;
  blocked: string | null;
  saved: boolean;
  panel: Panel;
}

export interface Preferences {
  theme: Theme;
  languages?: Languages;
}

export type WorkspaceId = string;
export type UiLanguage = 'system' | 'zhHans' | 'zhHant' | 'en';
export type WebLanguage = 'interface' | 'siteDefault' | Exclude<UiLanguage, 'system'>;
export interface Languages { ui: UiLanguage; web: WebLanguage }
export interface Workspace {
  id: WorkspaceId;
  name: string;
  archived: boolean;
  lastSite: SiteId;
  split: boolean;
  left: SiteId;
  right: SiteId;
  focus: 'left' | 'right';
  ratioPercent: number;
  autoRelease?: boolean;
  /** SITE_ORDER, null inherits the global preference. */
  overrides: (WebLanguage | null)[];
}
export type ApplyLanguage = 'preview' | 'nextStart' | 'reloadNow';
export type WorkspaceAction =
  | { kind: 'list' }
  | { kind: 'autoRelease'; id: WorkspaceId; enabled: boolean }
  | { kind: 'releaseBackground'; id: WorkspaceId }
  | { kind: 'create'; name: string }
  | { kind: 'rename'; id: WorkspaceId; name: string }
  | { kind: 'archive' | 'restore'; id: WorkspaceId }
  | { kind: 'switch'; id: WorkspaceId; from: WorkspaceId; confirmed: boolean }
  | { kind: 'languages'; languages: Languages; apply: ApplyLanguage }
  | { kind: 'override'; id: WorkspaceId; site: SiteId; value: WebLanguage | null; apply: ApplyLanguage };
export interface WorkspaceIndex {
  version: 1;
  active: WorkspaceId;
  spaces: Workspace[];
  legacy: boolean;
}
export interface WorkspaceState {
  index: WorkspaceIndex;
  languages: Languages;
  /** Preview reports affected sites in the active space without changing settings. */
  affected: SiteId[];
  pending: SiteId[];
  reloadFailed: SiteId[];
  released?: SiteId[];
  retained?: SiteId[];
}

export interface Snippet {
  id: string;
  title: string;
  content: string;
}
export type SnippetAction =
  | { kind: 'list' }
  | { kind: 'create'; title: string; content: string }
  | { kind: 'update'; id: string; title: string; content: string }
  | { kind: 'delete'; id: string };
export interface SnippetState {
  workspace: WorkspaceId;
  workspaceName: string;
  snippets: Snippet[];
}

export const SITE_ORDER: readonly SiteId[] = ['whatsapp', 'x', 'instagram', 'telegram'];

export const SITE_NAMES: Record<SiteId, string> = {
  whatsapp: 'WhatsApp',
  x: 'X',
  instagram: 'Instagram',
  telegram: 'Telegram',
};

export const PHASE_LABELS: Record<Phase, string> = {
  creating: '正在创建',
  loading: '加载中',
  partial: '资源加载较慢',
  ready: '已加载',
  failed: '加载失败',
  crashed: '页面已停止',
  unresponsive: '页面无响应',
  timeout: '加载超时',
  storage: '目录不可用',
  display: '显示失败',
};
