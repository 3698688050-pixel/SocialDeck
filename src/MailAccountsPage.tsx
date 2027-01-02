import { useEffect, useRef, useState } from 'react';
import type { AppBridge } from './bridge';
import type { ResolvedUi } from './i18n';
import type {
  BridgeConfig,
  MailAccount,
  MailAccountsState,
  MailAuthMethod,
  MailDiscoveryResult,
  MailEndpoint,
  MailError,
  MailTestResult,
  TlsMode,
} from './mail';
import type { WorkspaceId } from './model';

type WizardMode = 'standard' | 'web';
type ProviderPreset = NonNullable<MailAccountsState['presets']>[number];

const COPY: Record<
  ResolvedUi,
  {
    title: string;
    subtitle: string;
    tabStandard: string;
    tabWeb: string;
    displayName: string;
    address: string;
    login: string;
    domain: string;
    discover: string;
    imapHost: string;
    imapPort: string;
    smtpHost: string;
    smtpPort: string;
    tlsMode: string;
    tlsImplicit: string;
    tlsStartTls: string;
    authMode: string;
    authAppPassword: string;
    authPassword: string;
    authOauth: string;
    authAccessToken: string;
    passwordLabel: string;
    appPasswordHint: string;
    oauthHint: string;
    oauthClientId: string;
    oauthAuthEndpoint: string;
    oauthTokenEndpoint: string;
    oauthScope: string;
    bridgeMode: string;
    bridgeCertSha256: string;
    bridgeHint: string;
    applyPreset: string;
    webmailUrl: string;
    webmailHint: string;
    testConnection: string;
    saveAccount: string;
    testPassed: string;
    testFailed: string;
    tlsErrorHint: string;
    saved: string;
    deleted: string;
    empty: string;
    deleteBtn: string;
    confirmDeleteTitle: string;
    confirmDeleteBody: string;
    confirmDeleteBtn: string;
    cancel: string;
    modeStandard: string;
    modeWeb: string;
    modeStandardDesc: string;
    modeWebDesc: string;
    openWebmail: string;
    webmailOpened: string;
    close: string;
    noCopyPassword: string;
    candidates: string;
  }
> = {
  zhHans: {
    title: '邮箱账号',
    subtitle: '账号与凭据仅按当前工作空间隔离保存，不会显示或复制已保存的密码。',
    tabStandard: '标准 IMAP / SMTP',
    tabWeb: '通用网页邮箱',
    displayName: '显示名称',
    address: '邮箱地址',
    login: '登录账号（默认同邮箱）',
    domain: '域名',
    discover: '自动检测',
    imapHost: 'IMAP 服务器',
    imapPort: 'IMAP 端口',
    smtpHost: 'SMTP 服务器（可选）',
    smtpPort: 'SMTP 端口',
    tlsMode: 'TLS 模式',
    tlsImplicit: '隐式 TLS（推荐）',
    tlsStartTls: '强制 STARTTLS',
    authMode: '认证方式',
    authAppPassword: '应用专用密码',
    authPassword: '账号密码',
    authOauth: 'OAuth 授权',
    authAccessToken: '访问令牌（Bearer）',
    passwordLabel: '密码 / 应用专用密码',
    appPasswordHint: 'Gmail、QQ、网易、Yahoo 等建议在服务商安全设置中生成应用专用密码。',
    oauthHint: '使用你自有的 OAuth 公共客户端（PKCE S256）；将打开系统默认浏览器授权，不在内嵌网页中登录，也不需要客户端密钥。',
    oauthClientId: 'OAuth Client ID',
    oauthAuthEndpoint: '授权端点（HTTPS）',
    oauthTokenEndpoint: 'Token 端点（HTTPS）',
    oauthScope: '授权范围（scope）',
    bridgeMode: '本地桥接模式（仅回环地址）',
    bridgeCertSha256: '服务器证书 SHA-256 指纹（64 位十六进制）',
    bridgeHint: '仅在显式勾选且 IMAP 主机均为同一回环地址时使用证书指纹；公网主机仍强制 WebPKI 校验。',
    applyPreset: '使用推荐配置',
    webmailUrl: 'HTTPS 网页邮箱地址',
    webmailHint: '将在独立的 WebView 数据目录中打开，不纳入统一收件箱，也不会读取页面内容。',
    testConnection: '测试连接',
    saveAccount: '保存账号',
    testPassed: '连接测试通过（未发送任何测试邮件）。',
    testFailed: '连接测试未通过：{code}',
    tlsErrorHint: '无法建立受信任的 TLS 连接，请核对服务器主机名、证书与端口。已拒绝明文降级。',
    saved: '邮箱账号已保存。',
    deleted: '已从本机移除该账号及其凭据引用（不会删除服务器邮件）。',
    empty: '当前空间尚未添加邮箱账号。',
    deleteBtn: '删除',
    confirmDeleteTitle: '删除本地邮箱账号？',
    confirmDeleteBody: '只删除本机索引和凭据引用，不会删除服务器邮件或网页浏览数据。',
    confirmDeleteBtn: '确认删除',
    cancel: '取消',
    modeStandard: '标准连接器',
    modeWeb: '网页模式',
    modeStandardDesc: '支持统一收件箱、增量同步与邮件提醒',
    modeWebDesc: '独立 HTTPS WebView 窗口，不纳入统一收件箱',
    openWebmail: '打开网页邮箱',
    webmailOpened: '已在独立隔离窗口打开网页邮箱。',
    close: '关闭',
    noCopyPassword: '密码仅写入 Windows 凭据管理器，界面不回显、不提供复制。',
    candidates: '已检测到候选服务器，请确认后使用。',
  },
  zhHant: {
    title: '郵箱帳號',
    subtitle: '帳號與憑證僅依目前工作空間隔離儲存，不會顯示或複製已儲存的密碼。',
    tabStandard: '標準 IMAP / SMTP',
    tabWeb: '通用網頁郵箱',
    displayName: '顯示名稱',
    address: '郵箱地址',
    login: '登入帳號（預設同郵箱）',
    domain: '網域',
    discover: '自動偵測',
    imapHost: 'IMAP 伺服器',
    imapPort: 'IMAP 連接埠',
    smtpHost: 'SMTP 伺服器（可選）',
    smtpPort: 'SMTP 連接埠',
    tlsMode: 'TLS 模式',
    tlsImplicit: '隱式 TLS（建議）',
    tlsStartTls: '強制 STARTTLS',
    authMode: '驗證方式',
    authAppPassword: '應用程式專用密碼',
    authPassword: '帳號密碼',
    authOauth: 'OAuth 授權',
    authAccessToken: '存取權杖（Bearer）',
    passwordLabel: '密碼 / 應用程式專用密碼',
    appPasswordHint: 'Gmail、QQ、網易、Yahoo 等建議在服務商安全設定中建立應用程式專用密碼。',
    oauthHint: '使用你自有的 OAuth 公共用戶端（PKCE S256）；將開啟系統預設瀏覽器授權，不在內嵌網頁中登入，也不需要用戶端密鑰。',
    oauthClientId: 'OAuth Client ID',
    oauthAuthEndpoint: '授權端點（HTTPS）',
    oauthTokenEndpoint: 'Token 端點（HTTPS）',
    oauthScope: '授權範圍（scope）',
    bridgeMode: '本機橋接模式（僅回環位址）',
    bridgeCertSha256: '伺服器憑證 SHA-256 指紋（64 位十六進位）',
    bridgeHint: '僅在明確勾選且 IMAP 主機皆為同一回環位址時使用憑證指紋；公網主機仍強制 WebPKI 驗證。',
    applyPreset: '使用推薦設定',
    webmailUrl: 'HTTPS 網頁郵箱網址',
    webmailHint: '會在獨立的 WebView 資料目錄中開啟，不納入統一收件匣，也不會讀取頁面內容。',
    testConnection: '測試連線',
    saveAccount: '儲存帳號',
    testPassed: '連線測試通過（未傳送任何測試郵件）。',
    testFailed: '連線測試未通過：{code}',
    tlsErrorHint: '無法建立受信任的 TLS 連線，請確認伺服器主機名稱、憑證與連接埠。已拒絕明文降級。',
    saved: '郵箱帳號已儲存。',
    deleted: '已從本機移除該帳號及其憑證參照（不會刪除伺服器郵件）。',
    empty: '目前空間尚未新增郵箱帳號。',
    deleteBtn: '刪除',
    confirmDeleteTitle: '刪除本機郵箱帳號？',
    confirmDeleteBody: '僅刪除本機索引與憑證參照，不會刪除伺服器郵件或網頁瀏覽資料。',
    confirmDeleteBtn: '確認刪除',
    cancel: '取消',
    modeStandard: '標準連接器',
    modeWeb: '網頁模式',
    modeStandardDesc: '支援統一收件匣、增量同步與郵件提醒',
    modeWebDesc: '獨立 HTTPS WebView 視窗，不納入統一收件匣',
    openWebmail: '開啟網頁郵箱',
    webmailOpened: '已在獨立隔離視窗開啟網頁郵箱。',
    close: '關閉',
    noCopyPassword: '密碼僅寫入 Windows 認證管理員，介面不回顯、不提供複製。',
    candidates: '已偵測到候選伺服器，請確認後使用。',
  },
  en: {
    title: 'Mail accounts',
    subtitle: 'Accounts and credentials are isolated per workspace. Saved passwords are never shown or copied.',
    tabStandard: 'Standard IMAP / SMTP',
    tabWeb: 'Webmail',
    displayName: 'Display name',
    address: 'Email address',
    login: 'Login name (defaults to email)',
    domain: 'Domain',
    discover: 'Auto-detect',
    imapHost: 'IMAP host',
    imapPort: 'IMAP port',
    smtpHost: 'SMTP host (optional)',
    smtpPort: 'SMTP port',
    tlsMode: 'TLS mode',
    tlsImplicit: 'Implicit TLS (recommended)',
    tlsStartTls: 'Require STARTTLS',
    authMode: 'Authentication',
    authAppPassword: 'App password',
    authPassword: 'Password',
    authOauth: 'OAuth',
    authAccessToken: 'Access token (Bearer)',
    passwordLabel: 'Password / App password',
    appPasswordHint: 'For Gmail, QQ, NetEase, or Yahoo, create an app-specific password in your provider security settings.',
    oauthHint: 'Use your own OAuth public client (PKCE S256). The system browser will open for authorization; no client secret is stored and no login runs inside an embedded page.',
    oauthClientId: 'OAuth Client ID',
    oauthAuthEndpoint: 'Authorization endpoint (HTTPS)',
    oauthTokenEndpoint: 'Token endpoint (HTTPS)',
    oauthScope: 'Scope',
    bridgeMode: 'Local bridge mode (loopback only)',
    bridgeCertSha256: 'Server certificate SHA-256 pin (64 hex digits)',
    bridgeHint: 'Only used when explicitly enabled and IMAP hosts are the same loopback address. Public hosts always use WebPKI verification.',
    applyPreset: 'Use recommended settings',
    webmailUrl: 'HTTPS webmail URL',
    webmailHint: 'Opens in an isolated WebView profile. It is not merged into the unified inbox and page content is never read.',
    testConnection: 'Test connection',
    saveAccount: 'Save account',
    testPassed: 'Connection test passed (no email was sent).',
    testFailed: 'Connection test failed: {code}',
    tlsErrorHint: 'Trusted TLS could not be established. Check host, certificate, and port. Plaintext fallback is blocked.',
    saved: 'Mail account saved.',
    deleted: 'Removed local account and credential references (server mail is untouched).',
    empty: 'No mail accounts in this workspace yet.',
    deleteBtn: 'Delete',
    confirmDeleteTitle: 'Delete local mail account?',
    confirmDeleteBody: 'Only the local index and credential references are removed. Server mail and browser data are kept.',
    confirmDeleteBtn: 'Confirm delete',
    cancel: 'Cancel',
    modeStandard: 'Standard connector',
    modeWeb: 'Web mode',
    modeStandardDesc: 'Unified inbox, incremental sync, and mail alerts',
    modeWebDesc: 'Isolated HTTPS WebView window; not merged into unified inbox',
    openWebmail: 'Open webmail',
    webmailOpened: 'Opened webmail in an isolated window.',
    close: 'Close',
    noCopyPassword: 'Passwords are written to Windows Credential Manager only and never echoed or copied.',
    candidates: 'Candidate servers found. Review before saving.',
  },
};

export interface MailAccountsPageProps {
  bridge: AppBridge;
  workspaceId: WorkspaceId;
  ui: ResolvedUi;
  onClose?: () => void;
  standardOnly?: boolean;
}

export function MailAccountsPage({ bridge, workspaceId, ui, onClose, standardOnly = false }: MailAccountsPageProps) {
  const c = COPY[ui];
  const failure = c.testFailed.replace('{code}', 'operation_failed');
  const review = {zhHans: '已核对上述服务器、端口和 TLS 模式，允许向其验证登录', zhHant: '已核對以上伺服器、連接埠及 TLS 模式，允許向其驗證登入', en: 'I verified the hosts, ports and TLS modes and approve authentication'}[ui];
  const [reviewed, setReviewed] = useState(false);
  const [mode, setMode] = useState<WizardMode>('standard');
  const [accounts, setAccounts] = useState<MailAccount[]>([]);
  const [displayName, setDisplayName] = useState('');
  const [address, setAddress] = useState('');
  const [login, setLogin] = useState('');
  const [imapHost, setImapHost] = useState('');
  const [imapPort, setImapPort] = useState('993');
  const [smtpHost, setSmtpHost] = useState('');
  const [smtpPort, setSmtpPort] = useState('465');
  const [tls, setTls] = useState<TlsMode>('implicit');
  const [smtpTls, setSmtpTls] = useState<TlsMode>('implicit');
  const [auth, setAuth] = useState<MailAuthMethod>('appPassword');
  const [password, setPassword] = useState('');
  const [oauthClientId, setOauthClientId] = useState('');
  const [oauthAuth, setOauthAuth] = useState('');
  const [oauthToken, setOauthToken] = useState('');
  const [oauthScope, setOauthScope] = useState('');
  const [bridgeMode, setBridgeMode] = useState(false);
  const [bridgePin, setBridgePin] = useState('');
  const [preset, setPreset] = useState<ProviderPreset | null>(null);
  const [webmailUrl, setWebmailUrl] = useState('');
  const [discovery, setDiscovery] = useState<MailDiscoveryResult | null>(null);
  const [testResult, setTestResult] = useState<MailTestResult | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [pendingDelete, setPendingDelete] = useState<MailAccount | null>(null);
  const [busy, setBusy] = useState(false);
  const requestRev = useRef(0);

  useEffect(() => {
    const rev = ++requestRev.current;
    void bridge
      .mailAccounts(workspaceId, { kind: 'list' })
      .then((state) => {
        if (rev === requestRev.current && state.workspace === workspaceId) {
          setAccounts(state.accounts);
        }
      })
      .catch(() => {
        if (rev === requestRev.current) setStatus(failure);
      });
    return () => {
      requestRev.current += 1;
    };
  }, [bridge, workspaceId]);

  useEffect(() => {
    const value = address.trim();
    const domain = value.includes('@') ? value.split('@').pop()!.toLowerCase() : '';
    if (!domain) {
      setPreset(null);
      return;
    }
    let current = true;
    void bridge
      .mailAccounts(workspaceId, { kind: 'listPresets', address: value })
      .then((state) => {
        if (!current || state.workspace !== workspaceId) return;
        setPreset(state.presets?.find((item) => item.domains.includes(domain)) ?? null);
      })
      .catch(() => {
        if (current) setPreset(null);
      });
    return () => {
      current = false;
    };
  }, [address, bridge, workspaceId]);

  function buildEndpoints(): { imap: MailEndpoint; smtp: MailEndpoint | null } {
    const imap: MailEndpoint = {
      host: imapHost.trim(),
      port: Number(imapPort),
      tls,
      auth,
    };
    const smtp = smtpHost.trim()
      ? { host: smtpHost.trim(), port: Number(smtpPort), tls: smtpTls, auth }
      : null;
    return { imap, smtp };
  }

  function buildBridge(): BridgeConfig | null {
    if (!bridgeMode) return null;
    return { host: imapHost.trim(), certificateSha256: bridgePin.trim() };
  }

  function applyPreset() {
    if (!preset) return;
    setImapHost(preset.imap.host);
    setImapPort(String(preset.imap.port));
    setTls(preset.imap.tls);
    setSmtpHost(preset.smtp.host);
    setSmtpPort(String(preset.smtp.port));
    setSmtpTls(preset.smtp.tls);
    setAuth(preset.imap.auth === 'oauth' ? 'appPassword' : preset.imap.auth);
    setReviewed(false);
    setTestResult(null);
  }

  async function handleDiscover() {
    const domain = address.includes('@') ? address.split('@')[1].trim() : address.trim();
    if (!domain) return;
    const rev = ++requestRev.current;
    setReviewed(false);
    setPassword('');
    setImapHost(''); setSmtpHost(''); setTestResult(null);
    setBusy(true);
    setStatus(null);
    try {
      const state = await bridge.mailAccounts(workspaceId, { kind: 'discover', domain });
      if (rev !== requestRev.current || state.workspace !== workspaceId) return;
      if (!state.discovery?.imap.length) {
        setDiscovery(null);
        setStatus({zhHans:'未发现 IMAP 服务，请手动配置。',zhHant:'未找到 IMAP 服務，請手動設定。',en:'No IMAP service found. Configure it manually.'}[ui]);
        return;
      }
      setDiscovery(state.discovery);
      if (state.discovery?.imap[0]) {
        setImapHost(state.discovery.imap[0].host);
        setImapPort(String(state.discovery.imap[0].port));
        setTls(state.discovery.imap[0].tls);
      }
      if (state.discovery?.smtp[0]) {
        setSmtpHost(state.discovery.smtp[0].host);
        setSmtpPort(String(state.discovery.smtp[0].port));
        setSmtpTls(state.discovery.smtp[0].tls);
      }
    } catch {
      if (rev === requestRev.current) setStatus(failure);
    } finally {
      if (rev === requestRev.current) setBusy(false);
    }
  }

  async function handleTest() {
    const { imap, smtp } = buildEndpoints();
    const rev = ++requestRev.current;
    setBusy(true);
    setStatus(null);
    setTestResult(null);
    try {
      const state = await bridge.mailAccounts(workspaceId, {
        kind: 'testConnection',
        address: address.trim(),
        login: (login || address).trim(),
        imap,
        smtp,
        password,
        bridge: buildBridge(),
      });
      if (rev !== requestRev.current || state.workspace !== workspaceId) return;
      setTestResult(state.testResult);
      if (state.testResult?.imapOk && (!smtp || state.testResult.smtpOk)) {
        setStatus(c.testPassed);
      } else {
        const code: MailError = state.testResult?.error ?? 'operation_failed';
        const base = c.testFailed.replace('{code}', code);
        setStatus(
          code === 'insecure_transport' || code === 'certificate_mismatch'
            ? `${base} ${c.tlsErrorHint}`
            : base,
        );
      }
    } catch {
      if (rev === requestRev.current) setStatus(failure);
    } finally {
      if (rev === requestRev.current) setBusy(false);
    }
  }

  async function handleSave() {
    if (busy || (mode === 'standard' && !reviewed)) return;
    const rev = ++requestRev.current;
    setBusy(true);
    setStatus(null);
    try {
      if (mode === 'standard') {
        const { imap, smtp } = buildEndpoints();
        const common = {
          displayName: displayName.trim() || address.trim(),
          address: address.trim(),
          login: (login || address).trim(),
          imap,
          smtp,
        };
        const state =
          auth === 'oauth'
            ? await bridge.mailAccounts(workspaceId, {
                kind: 'oauthStart',
                ...common,
                oauth: {
                  authorizationEndpoint: oauthAuth.trim(),
                  tokenEndpoint: oauthToken.trim(),
                  clientId: oauthClientId.trim(),
                  scope: oauthScope.trim(),
                },
                bridge: buildBridge(),
              })
            : await bridge.mailAccounts(workspaceId, {
                kind: 'addStandard',
                ...common,
                password,
                bridge: buildBridge(),
              });
        if (rev !== requestRev.current || state.workspace !== workspaceId) return;
        setAccounts(state.accounts);
        setPassword('');
        setOauthClientId('');
        setOauthAuth('');
        setOauthToken('');
        setOauthScope('');
        setBridgeMode(false);
        setBridgePin('');
      } else {
        const state = await bridge.mailAccounts(workspaceId, {
          kind: 'addWeb',
          displayName: displayName.trim() || address.trim(),
          address: address.trim(),
          webmailUrl: webmailUrl.trim(),
        });
        if (rev !== requestRev.current || state.workspace !== workspaceId) return;
        setAccounts(state.accounts);
      }
      setDisplayName('');
      setAddress('');
      setLogin('');
      setWebmailUrl('');
      setImapHost(''); setSmtpHost(''); setReviewed(false); setDiscovery(null); setTestResult(null);
      setStatus(c.saved);
    } catch {
      if (rev === requestRev.current) setStatus(failure);
    } finally {
      if (rev === requestRev.current) setBusy(false);
    }
  }

  async function handleConfirmDelete() {
    if (!pendingDelete) return;
    const rev = ++requestRev.current;
    setBusy(true);
    setStatus(null);
    try {
      const state = await bridge.mailAccounts(workspaceId, {
        kind: 'delete',
        accountId: pendingDelete.scope.accountId,
        confirmed: true,
      });
      if (rev !== requestRev.current || state.workspace !== workspaceId) return;
      setAccounts(state.accounts);
      setPendingDelete(null);
      setStatus(c.deleted);
    } catch {
      if (rev === requestRev.current) setStatus(failure);
    } finally {
      if (rev === requestRev.current) setBusy(false);
    }
  }

  async function handleOpenWebmail(accountId: string) {
    const rev = ++requestRev.current;
    setBusy(true);
    setStatus(null);
    try {
      const state = await bridge.mailAccounts(workspaceId, { kind: 'openWebmail', accountId });
      if (rev !== requestRev.current || state.workspace !== workspaceId) return;
      setStatus(c.webmailOpened);
    } catch {
      if (rev === requestRev.current) setStatus(failure);
    } finally {
      if (rev === requestRev.current) setBusy(false);
    }
  }

  return (
    <section className="mail-accounts-page" aria-label={c.title}>
      <header>
        <h2>{c.title}</h2>
        <p>{c.subtitle}</p>
        {onClose && (
          <button type="button" onClick={onClose}>
            {c.close}
          </button>
        )}
      </header>

      {!standardOnly && <div role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={mode === 'standard'}
          onClick={() => setMode('standard')}
        >
          {c.tabStandard}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === 'web'}
          onClick={() => {setMode('web'); setPassword(''); setReviewed(false);}}
        >
          {c.tabWeb}
        </button>
      </div>}

      <form
        autoComplete="off"
        onChange={e => { if (!(e.target instanceof HTMLInputElement && e.target.type === 'checkbox')) { setReviewed(false); setStatus(null); setTestResult(null); } }}
        onSubmit={(event) => {
          event.preventDefault();
          void handleSave();
        }}
      >
        <fieldset disabled={busy}>
        <label>
          {c.displayName}
          <input value={displayName} onChange={(e) => setDisplayName(e.target.value)} />
        </label>
        <label>
          {c.address}
          <input
            type="email"
            value={address}
            onChange={(e) => setAddress(e.target.value)}
            required
          />
        </label>

        {mode === 'standard' ? (
          <>
            <button type="button" onClick={() => void handleDiscover()} disabled={busy || !address}>
              {c.discover}
            </button>
            {discovery && (
              <p>
                {c.candidates} ({discovery.domain})
              </p>
            )}
            {preset && (
              <div>
                <p>{preset.credentialHint}</p>
                <button type="button" onClick={applyPreset} disabled={busy}>
                  {c.applyPreset}
                </button>
              </div>
            )}
            <label>
              {c.login}
              <input value={login} onChange={(e) => setLogin(e.target.value)} />
            </label>
            <label>
              {c.imapHost}
              <input value={imapHost} onChange={(e) => setImapHost(e.target.value)} required />
            </label>
            <label>
              {c.imapPort}
              <input type="number" min="1" max="65535" value={imapPort} onChange={(e) => setImapPort(e.target.value)} required />
            </label>
            <label>
              {c.smtpHost}
              <input value={smtpHost} onChange={(e) => setSmtpHost(e.target.value)} />
            </label>
            <label>
              {c.smtpPort}
              <input type="number" min="1" max="65535" value={smtpPort} onChange={(e) => setSmtpPort(e.target.value)} required={!!smtpHost} />
            </label>
            <label>
              IMAP {c.tlsMode}
              <select value={tls} onChange={(e) => setTls(e.target.value as TlsMode)}>
                <option value="implicit">{c.tlsImplicit}</option>
                <option value="startTls">{c.tlsStartTls}</option>
              </select>
            </label>
            {smtpHost && <label>SMTP {c.tlsMode}
              <select value={smtpTls} onChange={e => setSmtpTls(e.target.value as TlsMode)}>
                <option value="implicit">{c.tlsImplicit}</option>
                <option value="startTls">{c.tlsStartTls}</option>
              </select>
            </label>}
            <label>
              {c.authMode}
              <select value={auth} onChange={(e) => setAuth(e.target.value as MailAuthMethod)}>
                <option value="appPassword">{c.authAppPassword}</option>
                <option value="password">{c.authPassword}</option>
                <option value="accessToken">{c.authAccessToken}</option>
                <option value="oauth">{c.authOauth}</option>
              </select>
            </label>
            <p>{auth === 'oauth' ? c.oauthHint : c.appPasswordHint}</p>
            {auth === 'oauth' && (
              <>
                <label>
                  {c.oauthClientId}
                  <input required value={oauthClientId} onChange={(e) => setOauthClientId(e.target.value)} />
                </label>
                <label>
                  {c.oauthAuthEndpoint}
                  <input type="url" required value={oauthAuth} onChange={(e) => setOauthAuth(e.target.value)} placeholder="https://accounts.example.com/authorize" />
                </label>
                <label>
                  {c.oauthTokenEndpoint}
                  <input type="url" required value={oauthToken} onChange={(e) => setOauthToken(e.target.value)} placeholder="https://accounts.example.com/token" />
                </label>
                <label>
                  {c.oauthScope}
                  <input required value={oauthScope} onChange={(e) => setOauthScope(e.target.value)} placeholder="openid email" />
                </label>
              </>
            )}
            {auth !== 'oauth' && (
              <label>
                {c.passwordLabel}
                <input
                  type="password"
                  required
                  onCopy={event => event.preventDefault()}
                  onCut={event => event.preventDefault()}
                  autoComplete="off"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                />
              </label>
            )}
            <label className="mail-review">
              <input
                type="checkbox"
                checked={bridgeMode}
                onChange={(e) => setBridgeMode(e.target.checked)}
              />
              {c.bridgeMode}
            </label>
            {bridgeMode && (
              <label>
                {c.bridgeCertSha256}
                <input
                  value={bridgePin}
                  onChange={(e) => setBridgePin(e.target.value)}
                  required
                  pattern="[0-9a-fA-F]{64}"
                />
              </label>
            )}
            {bridgeMode && <p>{c.bridgeHint}</p>}
            <p>{c.noCopyPassword}</p>
            <label className="mail-review"><input type="checkbox" required checked={reviewed} onChange={e => setReviewed(e.target.checked)} />{review}</label>
            <button type="button" onClick={e => { if (e.currentTarget.form?.reportValidity()) void handleTest(); }} disabled={busy || !imapHost || !reviewed || auth === 'oauth'}>
              {c.testConnection}
            </button>
          </>
        ) : (
          <>
            <label>
              {c.webmailUrl}
              <input
                type="url"
                placeholder="https://mail.example.com"
                value={webmailUrl}
                onChange={(e) => setWebmailUrl(e.target.value)}
                required
              />
            </label>
            <p>{c.webmailHint}</p>
          </>
        )}

        <button type="submit" disabled={busy || (mode === 'standard' && !reviewed)}>
          {c.saveAccount}
        </button>
        </fieldset>
      </form>

      {status && (
        <p role="status">
          {status}
          {testResult && !testResult.imapOk && testResult.error ? ` (${testResult.error})` : ''}
        </p>
      )}

      <div>
        {accounts.length === 0 ? (
          <p>{c.empty}</p>
        ) : (
          <ul>
            {accounts.map((account) => (
              <li key={account.scope.accountId}>
                <strong>{account.displayName || account.address}</strong> ({account.address}) ·{' '}
                <span>{account.connection.mode === 'web' ? c.modeWeb : c.modeStandard}</span>{' '}
                <small>
                  {account.connection.mode === 'web' ? c.modeWebDesc : c.modeStandardDesc}
                </small>{' '}
                {account.connection.mode === 'web' && account.connection.url && (
                  <button
                    type="button"
                    onClick={() => void handleOpenWebmail(account.scope.accountId)}
                    disabled={busy}
                  >
                    {c.openWebmail}
                  </button>
                )}{' '}
                <button type="button" onClick={() => setPendingDelete(account)} disabled={busy}>
                  {c.deleteBtn}
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>

      {pendingDelete && (
        <div
          role="dialog"
          aria-label={c.confirmDeleteTitle}
          onKeyDown={(event) => {
            event.key === 'Escape' && !event.nativeEvent.isComposing && !busy && (event.preventDefault(), setPendingDelete(null));
          }}
        >
          <h3>{c.confirmDeleteTitle}</h3>
          <p>{c.confirmDeleteBody}</p>
          <div className="dialog-actions">
            <button type="button" className="dialog-button danger" onClick={() => void handleConfirmDelete()} disabled={busy}>
              {c.confirmDeleteBtn}
            </button>
            <button type="button" autoFocus className="dialog-button secondary" onClick={() => setPendingDelete(null)} disabled={busy}>
              {c.cancel}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
