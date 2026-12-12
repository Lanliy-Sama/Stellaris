<script module>
/**
 * ServiceManager —— 对应 lib/core/services/service_manager.dart 的全部装配。
 * 包含：数据库初始化、15 个状态、领域服务（房间/服务器/网络配置/设置/主题/防火墙）、
 * 连接管理器（ServerConnectionManager + 状态轮询 + 网络监视器）、更新检查、
 * 日志捕获（Tauri 事件 / Mock）、启动自动连接守卫。
 */
import * as db from '../db/Db.svelte';
import * as rust from '../rust/Api.svelte';
import { CoState } from '../stores/Enums.svelte';
import {
  isDeprecatedServer,
  isValidIpAddress,
  isValidCIDR,
  pingHost,
  intToIp,
} from '../utils/Network.svelte';
import {
  parseNetworkConfigShare,
  networkConfigShareFromState,
} from '../utils/RoomShareCodec.svelte';
import { localHostname, isTauri, isWindows, isAndroid } from '../utils/Platform.svelte';

export const QUALITY_PROFILES = {
  netease: [
    { value: 'standard', labelKey: 'quality_netease_standard', vip: false },
    { value: 'medium', labelKey: 'quality_netease_medium', vip: false },
    { value: 'high', labelKey: 'quality_netease_high', vip: false },
    { value: 'lossless', labelKey: 'quality_netease_lossless', vip: true },
    { value: 'hires', labelKey: 'quality_netease_hires', vip: true },
  ],
  qq: [
    { value: 'standard', labelKey: 'quality_qq_standard', vip: false },
    { value: 'high', labelKey: 'quality_qq_high', vip: true },
    { value: 'lossless', labelKey: 'quality_qq_lossless', vip: true },
  ],
  kugou: [
    { value: 'standard', labelKey: 'quality_kugou_standard', vip: false },
    { value: 'high', labelKey: 'quality_kugou_high', vip: true },
    { value: 'lossless', labelKey: 'quality_kugou_lossless', vip: true },
  ],
};

/* ============ 状态类（原 src/lib/stores/states.svelte.js，已内联） ============ */
/**
 * 全部响应式状态（Svelte 5 runes 版 ServiceManager 状态层）。
 * 每个 class 与原 Dart 的 core/states/*.dart 字段一一对应。
 * （Svelte 5 的 $state 类字段会生成响应式代理，方法内 this.x 读写自动追踪）
 */

/* ============ ThemeState ============ */
export class ThemeState {
  themeColor = $state('#2196F3'); // 默认 Colors.blue
  themeMode = $state('system');
}

/* ============ UIState（临时态，不持久化） ============ */
export class UIState {
  selectedIndex = $state(0);
  hoveredIndex = $state(null);
  isDesktop = $state(false);
  isInBackground = $state(false);
  trayHidden = $state(false);

  goTo(tab) {
    this.selectedIndex = tab;
  }
  updateScreenSplitWidth(width) {
    this.isDesktop = width > 480;
  }
  setBackground(v) {
    this.isInBackground = v;
  }
}

/* ============ RoomState ============ */
export class RoomState {
  rooms = $state([]);
  selectedRoom = $state(null);
  setRooms(list) {
    this.rooms = list;
  }
}

/* ============ ServerState ============ */
export class ServerState {
  servers = $state([]);
  setServers(list) {
    this.servers = list;
  }
}

/* ============ NetworkConfigState（与 NetConfig 字段一致） ============ */
export class NetworkConfigState {
  instanceName = $state('default');
  ipv4 = $state('');
  dhcp = $state(true);
  defaultProtocol = $state('tcp');
  devName = $state('');
  enableEncryption = $state(true);
  enableIpv6 = $state(true);
  mtu = $state(1360);
  latencyFirst = $state(false);
  enableExitNode = $state(false);
  noTun = $state(false);
  enableSocks5 = $state(false);
  socks5Port = $state(1080);
  useSmoltcp = $state(false);
  relayNetworkWhitelist = $state('*');
  disableP2p = $state(false);
  enableUdpBroadcastRelay = $state(false);
  relayAllPeerRpc = $state(false);
  disableUdpHolePunching = $state(false);
  disableTcpHolePunching = $state(false);
  disableSymHolePunching = $state(false);
  multiThread = $state(true);
  dataCompressAlgo = $state(1);
  bindDevice = $state(true);
  enableKcpProxy = $state(true);
  disableKcpInput = $state(false);
  disableRelayKcp = $state(true);
  proxyForwardBySystem = $state(false);
  acceptDns = $state(false);
  privateMode = $state(false);
  enableQuicProxy = $state(false);
  disableQuicInput = $state(false);
  tcpWhitelist = $state('');
  udpWhitelist = $state('');
}

/* ============ PlayerState ============ */
export class PlayerState {
  playerName = $state('');
  listenList = $state(['tcp://0.0.0.0:0', 'udp://0.0.0.0:0']);
}

/* ============ DisplayState ============ */
export class DisplayState {
  sortOption = $state(0);
  sortOrder = $state(0);
  displayMode = $state(0);
  userListStyle = $state(0);

  get userListSimple() {
    return this.userListStyle === 0;
  }
}

/* ============ StartupState ============ */
export class StartupState {
  startup = $state(false);
  startupMinimize = $state(false);
  startupAutoConnect = $state(false);
}

/* ============ UpdateState ============ */
export class UpdateState {
  beta = $state(false);
  autoCheckUpdate = $state(true);
  downloadAccelerate = $state('auto');
  resolvedDownloadAccelerate = $state(null);
  latestVersion = $state(null);

  get hasNewVersion() {
    return this.latestVersion != null && this.latestVersion !== '';
  }
}

/* ============ ConnectionState ============ */
export class ConnectionState {
  connectionState = $state('idle');
  netStatus = $state(null);
}

/* ============ WindowState ============ */
export class WindowState {
  closeMinimize = $state(true);
}

/* ============ FirewallState ============ */
export class FirewallState {
  firewallStatus = $state(false);
  setFirewallStatus(v) {
    this.firewallStatus = v;
  }
}

/* ============ VpnState（自定义 VPN 网段） ============ */
export class VpnState {
  customVpn = $state([]);
  setCustomVpn(list) {
    this.customVpn = list;
  }
  addCustomVpn(value) {
    this.customVpn = [...this.customVpn, value];
  }
  removeCustomVpn(index) {
    const list = [...this.customVpn];
    list.splice(index, 1);
    this.customVpn = list;
  }
}

/* ============ AppSettingsState ============ */
export class AppSettingsState {
  appName = $state('Stellaris');
  enableConnectionNotification = $state(true);
  autoRetryOnFailure = $state(true);
  maxRetryCount = $state(3);
  reduceAnimationUpdates = $state(false);
  liquidGlass = $state(false);
  experimentalFeatures = $state(false);
  /* 自定义背景（data URL，null = 默认纯色背景）：存独立 app_assets 表 */
  customBackground = $state(null);
  logs = $state([]);
}

/* ============ BgmState（背景音乐） ============ */
export class BgmState {
  enabled = $state(false);
  volume = $state(60);       // 0-100，持久化
  tracks = $state([]);       // [{ id, trackId, name, ext, sortOrder }]（bgm_playlist 表）
  trackId = $state(null);    // 当前选中/播放的曲目 uuid（文件 bgm/<uuid>.<ext>）
  playing = $state(false);
  volumePulse = $state(0);   // 快捷键调整音量时自增（主屏灵动岛胶囊的显示触发器）
  volumeDelta = $state(1);   // 最近一次音量调整方向（1 上升 / -1 下降）
  /* 在线音乐（平台直连） */
  onlineQueue = $state([]);       // 在线播放队列 [{platform,key,title,artist}]
  onlineIndex = $state(-1);
  onlineTrack = $state(null);     // 当前在线播放的曲目
  lyricCapsuleEnabled = $state(true); // 灵动岛歌词胶囊开关
  lyricLines = $state(null);      // 当前曲目歌词 [{t,l}]（在线曲目从平台拉取）
  lyricFound = $state(false);
  lyricsFullScreen = $state(false);
  playbackMode = $state('sequence'); // sequence / random / loop
  musicQuality = $state('high'); // 兼容旧设置
  musicQualityByPlatform = $state({ netease: 'high', qq: 'high', kugou: 'high' });
  accountVip = $state({ netease: false, qq: false, kugou: false });
  desktopLyricsEnabled = $state(false);
  desktopLyricsClickThrough = $state(false);
  desktopLyricsTextColor = $state('#FFFFFF');
  desktopLyricsAuxColor = $state('#B3C7E6');
  smtcEnabled = $state(true); // 系统媒体控制（SMTC / MPRIS / Now Playing）
  /* 房间音乐账号权限：仅共享搜索/播放能力，不共享登录凭据 */
  roomShare = $state({ netease: true, qq: true, kugou: true });
}

/* ============ ServerStatusState ============ */
export class ServerStatusState {
  serverStatuses = $state({});
  activeServerIds = $state([]);
  _timer = null;

  setActiveServers(ids) {
    this.activeServerIds = ids;
  }

  async _checkOnce(servers, pingFn) {
    const map = {};
    for (const server of servers) {
      if (this.activeServerIds.includes(server.id)) {
        map[server.id] = 'inUse';
      } else {
        const ms = await pingFn(server.url);
        map[server.id] = ms != null ? 'online' : 'offline';
      }
    }
    this.serverStatuses = map;
  }

  startPeriodicCheck(servers, intervalMs, pingFn) {
    this.stopPeriodicCheck();
    this._checkOnce(servers, pingFn);
    this._timer = setInterval(() => {
      this._checkOnce(servers, pingFn);
    }, intervalMs);
  }

  stopPeriodicCheck() {
    if (this._timer) {
      clearInterval(this._timer);
      this._timer = null;
    }
  }
}

/* ============ 常量 ============ */
/* 更新源：本仓库（Stellaris fork 自行发布 Release） */
const ANDROID_PACKAGE = 'com.kevin.astral';
const GITHUB_OWNER = 'Lanliy-Sama';
const GITHUB_REPO = 'Stellaris';
const RELEASES_URL = `https://api.github.com/repos/${GITHUB_OWNER}/${GITHUB_REPO}/releases?per_page=20`;
const RELEASE_PAGE = `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}/releases`;
const NET_DISK_URL = 'https://astral.fan/quick-start/download-install/';
  const MIRRORS = ['https://gh-proxy.org/'];
const SPEED_TEST_URL = 'https://github.com/Lanliy-Sama/Stellaris';

/* ============ 应用版本 ============ */
/* 浏览器预览兜底常量；Tauri 模式下 _initVersion 从应用元数据读真实
 * 构建版本（release.yml 的 version 覆盖会写入 exe），关于卡与更新
 * 检查随之显示正确版本。 */
const APP_VERSION_FALLBACK = '1.0.1';

class ServiceManager {
  constructor() {
    /* 状态 */
    this.themeState = new ThemeState();
    this.uiState = new UIState();
    this.roomState = new RoomState();
    this.serverState = new ServerState();
    this.networkConfigState = new NetworkConfigState();
    this.playerState = new PlayerState();
    this.displayState = new DisplayState();
    this.startupState = new StartupState();
    this.updateState = new UpdateState();
    this.connectionState = new ConnectionState();
    this.windowState = new WindowState();
    this.firewallState = new FirewallState();
    this.vpnState = new VpnState();
    this.appSettingsState = new AppSettingsState();
    this.latencyHistory = $state({}); /* 曲线图数据源：peerKey -> [ms...] */
    this.serverStatusState = new ServerStatusState();
    this.bgmState = new BgmState();

    /* 连接管理 */
    this.appVersion = APP_VERSION_FALLBACK;
    this.initialized = false;
  }

  /* ==================== 初始化 ==================== */
  async init() {
    try {
      await db.initDb();
    } catch (e) {
      /* 初始化失败不阻断 UI：真实错误显示在日志页 */
      console.error('数据库初始化失败:', e);
      this.pushLog(String(e?.message || e));
    }

    const tasks = [
      this._initTheme(),
      this._initRooms(),
      this._initServers(),
      this._initNetworkConfig(),
      this._initAppSettings(),
      this._initFirewall(),
      this._initBgm(),
      this._initVersion(),
    ];
    await Promise.allSettled(tasks);

    /* 日志通道 */
    this._initLogCapture();
    /* 上次运行的原生崩溃现场：Rust 启动时已从 astral-panic.log 取出并清空，
     * 写进日志页 —— 设备上没有 adb 也能看到崩溃原因。 */
    if (isTauri()) {
      import('@tauri-apps/api/core')
        .then(({ invoke }) => invoke('last_crash_report'))
        .then((report) => {
          if (report) this.pushLog(`[crash] 上一次运行发生原生崩溃：${String(report).replace(/\s*\n\s*/g, ' ')}`);
        })
        .catch(() => {});
    }

    this.initialized = true;

    /* 启动自动连接 */
    this._tryStartupAutoConnect();
  }

  /* ---------- 主题 ---------- */
  async _initTheme() {
    const rows = await db.listAll('theme_settings');
    const row = rows.find((r) => r.id === 1);
    if (!row) {
      // 原版首次建库实际写入 0xFFFF5722（ThemeSettings 构造默认）
      await db.putRow('theme_settings', {
        id: 1,
        colorValue: 0xffff5722,
        themeModeValue: 'system',
      });
      this.themeState.themeColor = '#FF5722';
      this.themeState.themeMode = 'system';
    } else {
      const c = row.colorValue ?? 0xffff5722;
      const hex =
        '#' +
        Number(c)
          .toString(16)
          .padStart(8, '0')
          .slice(2);
      this.themeState.themeColor = hex.toUpperCase() === '#2196F3' ? '#2196F3' : hex;
      this.themeState.themeMode = row.themeModeValue || 'system';
    }
  }

  async updateThemeColor(colorHex) {
    this.themeState.themeColor = colorHex;
    try {
      const c = parseInt(colorHex.replace('#', ''), 16);
      await db.putRow('theme_settings', {
        id: 1,
        colorValue: c,
        themeModeValue: this.themeState.themeMode,
      });
    } catch (e) {
      /* 浏览器预览无 SQLite：状态已生效，仅持久化失败（与自定义背景一致） */
      console.warn('主题色持久化失败:', e);
    }
  }

  async updateThemeMode(mode) {
    this.themeState.themeMode = mode;
    try {
      const rows = await db.listAll('theme_settings');
      const row = rows.find((r) => r.id === 1) || { id: 1 };
      await db.putRow('theme_settings', {
        ...row,
        id: 1,
        colorValue: parseInt(this.themeState.themeColor.replace('#', ''), 16),
        themeModeValue: mode,
      });
    } catch (e) {
      /* 同上：浏览器预览下仅持久化失败 */
      console.warn('主题模式持久化失败:', e);
    }
  }

  /* ---------- 房间 ---------- */
  async _initRooms() {
    let rooms = await db.listAll('rooms');
    rooms.sort((a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0));
    if (rooms.length === 0) {
      const defaultRoom = {
        id: null,
        name: '默认房间',
        encrypted: true,
        roomName: String(Math.floor(100000 + Math.random() * 900000)),
        password: String(Math.floor(100000 + Math.random() * 900000)),
        messageKey: '',
        tags: [],
        servers: [],
        customParam: '',
        networkConfigJson: '',
        sortOrder: 0,
      };
      const saved = await db.putRow('rooms', defaultRoom);
      rooms = [saved];
    }
    this.roomState.rooms = rooms;
    const settings = await this._getSettings();
    if (settings.room != null) {
      this.roomState.selectedRoom = rooms.find((r) => r.id === settings.room) || null;
    }
  }

  async addRoom(room) {
    const saved = await db.putRow('rooms', { ...room, id: null });
    await this._refreshRooms();
    return saved;
  }

  async deleteRoom(id) {
    await db.deleteRow('rooms', id);
    if (this.roomState.selectedRoom?.id === id) {
      this.roomState.selectedRoom = null;
      const settings = await this._getSettings();
      await this._saveSettings({ ...settings, room: null });
    }
    await this._refreshRooms();
  }

  async updateRoom(room) {
    await db.putRow('rooms', room);
    await this._refreshRooms();
  }

  async reorderRooms(orderedRooms) {
    for (let i = 0; i < orderedRooms.length; i++) {
      await db.putRow('rooms', { ...orderedRooms[i], sortOrder: i });
    }
    await this._refreshRooms();
  }

  async setRoom(room) {
    this.roomState.selectedRoom = room;
    const settings = await this._getSettings();
    await this._saveSettings({ ...settings, room: room ? room.id : null });
  }

  async _refreshRooms() {
    let rooms = await db.listAll('rooms');
    rooms.sort((a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0));
    this.roomState.rooms = rooms;
    if (this.roomState.selectedRoom) {
      this.roomState.selectedRoom =
        rooms.find((r) => r.id === this.roomState.selectedRoom.id) || null;
    }
  }

  /* ---------- 服务器 ---------- */
  async _initServers() {
    let servers = await db.listAll('servers');
    // 清理废弃域名（ServerDao.init 逻辑）
    let changed = false;
    for (const s of servers) {
      if ((s.url || '').toLowerCase() === 'js.629957.xyz:11012') {
        s.name = '上海电信[可中转]';
        s.url = '225284.xyz:11010';
        s.tcp = true;
        await db.putRow('servers', s);
        changed = true;
        continue;
      }
      if (isDeprecatedServer(s.url)) {
        await db.deleteRow('servers', s.id);
        changed = true;
      }
    }
    if (changed) servers = await db.listAll('servers');
    servers.sort((a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0));
    if (servers.length === 0) {
      const seeded = await db.putRow('servers', {
        id: null,
        name: '上海电信[可中转]',
        url: '225284.xyz:11010',
        enable: false,
        tcp: true,
        faketcp: false,
        udp: false,
        ws: false,
        wss: false,
        quic: false,
        wg: false,
        txt: false,
        srv: false,
        http: false,
        https: false,
        sortOrder: 0,
      });
      servers = [seeded];
    }
    this.serverState.servers = servers;
  }

  async addServer(server) {
    const saved = await db.putRow('servers', { ...server, id: null });
    await this._refreshServers();
    return saved;
  }

  async updateServer(server) {
    await db.putRow('servers', server);
    await this._refreshServers();
  }

  async deleteServer(server) {
    await db.deleteRow('servers', server.id);
    await this._refreshServers();
  }

  async reorderServers(orderedServers) {
    for (let i = 0; i < orderedServers.length; i++) {
      await db.putRow('servers', { ...orderedServers[i], sortOrder: i });
    }
    await this._refreshServers();
  }

  async setServerEnable(server, enable) {
    await db.putRow('servers', { ...server, enable });
    await this._refreshServers();
  }

  getAllServers() {
    return this.serverState.servers;
  }

  async _refreshServers() {
    let servers = await db.listAll('servers');
    servers.sort((a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0));
    this.serverState.servers = servers;
  }

  /* ---------- 网络配置 ---------- */
  async _initNetworkConfig() {
    let rows = await db.listAll('net_config');
    let row = rows.find((r) => r.id === 1);
    if (!row) {
      row = { id: 1 };
      await db.putRow('net_config', row);
    }
    const settings = await this._getSettings();
    this._applyNetConfig(row, { autoSetMtu: settings.autoSetMTU !== false });
  }

  _applyNetConfig(row, { autoSetMtu }) {
    const s = this.networkConfigState;
    s.instanceName = row.instanceName ?? 'default';
    s.ipv4 = row.ipv4 ?? '';
    s.dhcp = row.dhcp !== false;
    s.defaultProtocol = row.default_protocol || 'tcp';
    s.enableEncryption = row.enable_encryption !== false;
    s.enableIpv6 = row.enable_ipv6 !== false;
    s.mtu = row.mtu ?? 1360;
    s.latencyFirst = row.latency_first === true;
    s.enableExitNode = row.enable_exit_node === true;
    s.noTun = row.no_tun === true;
    s.enableSocks5 = row.enable_socks5 === true;
    s.socks5Port = this._normalizeSocks5Port(row.socks5_port);
    s.useSmoltcp = row.use_smoltcp === true;
    s.relayNetworkWhitelist = row.relay_network_whitelist || '*';
    s.disableP2p = row.disable_p2p === true;
    s.enableUdpBroadcastRelay = row.enable_udp_broadcast_relay === true;
    s.relayAllPeerRpc = row.relay_all_peer_rpc === true;
    s.disableUdpHolePunching = row.disable_udp_hole_punching === true;
    s.disableTcpHolePunching = row.disable_tcp_hole_punching === true;
    s.disableSymHolePunching = row.disable_sym_hole_punching === true;
    s.multiThread = row.multi_thread !== false;
    s.dataCompressAlgo = row.data_compress_algo ?? 1;
    s.bindDevice = row.bind_device !== false;
    s.enableKcpProxy = row.enable_kcp_proxy !== false;
    s.disableKcpInput = row.disable_kcp_input === true;
    s.disableRelayKcp = row.disable_relay_kcp !== false;
    s.proxyForwardBySystem = row.proxy_forward_by_system === true;
    s.acceptDns = row.accept_dns === true;
    s.privateMode = row.private_mode === true;
    s.enableQuicProxy = row.enable_quic_proxy === true;
    s.disableQuicInput = row.disable_quic_input === true;
    s.tcpWhitelist = row.tcp_whitelist || '';
    s.udpWhitelist = row.udp_whitelist || '';
  }

  _normalizeSocks5Port(p) {
    const n = Number(p);
    if (!Number.isFinite(n) || n <= 0 || n > 65535) return 1080;
    return n;
  }

  async _persistNetConfig() {
    const s = this.networkConfigState;
    await db.putRow('net_config', {
      id: 1,
      netns: '',
      hostname: localHostname(),
      instance_name: s.instanceName,
      ipv4: s.ipv4,
      dhcp: s.dhcp,
      network_name: '',
      network_secret: '',
      listeners: [],
      peer: [],
      cidrproxy: [],
      connectionManagers: [],
      default_protocol: s.defaultProtocol,
      dev_name: '',
      enable_encryption: s.enableEncryption,
      enable_ipv6: s.enableIpv6,
      mtu: s.mtu,
      latency_first: s.latencyFirst,
      enable_exit_node: s.enableExitNode,
      no_tun: s.noTun,
      enable_socks5: s.enableSocks5,
      socks5_port: s.socks5Port,
      use_smoltcp: s.useSmoltcp,
      relay_network_whitelist: s.relayNetworkWhitelist,
      disable_p2p: s.disableP2p,
      enable_udp_broadcast_relay: s.enableUdpBroadcastRelay,
      relay_all_peer_rpc: s.relayAllPeerRpc,
      disable_udp_hole_punching: s.disableUdpHolePunching,
      disable_tcp_hole_punching: s.disableTcpHolePunching,
      disable_sym_hole_punching: s.disableSymHolePunching,
      multi_thread: s.multiThread,
      data_compress_algo: s.dataCompressAlgo,
      bind_device: s.bindDevice,
      enable_kcp_proxy: s.enableKcpProxy,
      disable_kcp_input: s.disableKcpInput,
      disable_relay_kcp: s.disableRelayKcp,
      proxy_forward_by_system: s.proxyForwardBySystem,
      accept_dns: s.acceptDns,
      private_mode: s.privateMode,
      enable_quic_proxy: s.enableQuicProxy,
      disable_quic_input: s.disableQuicInput,
      tcp_whitelist: s.tcpWhitelist,
      udp_whitelist: s.udpWhitelist,
    });
  }

  /* 各 update 方法：更新 signal + 持久化 */
  async updateIpv4(value) {
    this.networkConfigState.ipv4 = value;
    await this._persistNetConfig();
  }
  async updateDhcp(value) {
    this.networkConfigState.dhcp = value;
    await this._persistNetConfig();
  }
  async updateEnableEncryption(value) {
    this.networkConfigState.enableEncryption = value;
    this.networkConfigState.mtu = value ? 1360 : 1380; // 原版 MTU 联动
    await this._persistNetConfig();
  }
  async updateMtu(value) {
    this.networkConfigState.mtu = value;
    await this._persistNetConfig();
  }
  async updateLatencyFirst(value) {
    this.networkConfigState.latencyFirst = value;
    await this._persistNetConfig();
  }
  async updateDefaultProtocol(value) {
    this.networkConfigState.defaultProtocol = value;
    await this._persistNetConfig();
  }
  async updateNoTun(value) {
    this.networkConfigState.noTun = value;
    await this._persistNetConfig();
  }
  async updateEnableSocks5(value) {
    this.networkConfigState.enableSocks5 = value;
    await this._persistNetConfig();
  }
  async updateSocks5Port(value) {
    this.networkConfigState.socks5Port = this._normalizeSocks5Port(value);
    await this._persistNetConfig();
  }
  async updateDisableP2p(value) {
    this.networkConfigState.disableP2p = value;
    await this._persistNetConfig();
  }
  async updateEnableUdpBroadcastRelay(value) {
    this.networkConfigState.enableUdpBroadcastRelay = value;
    await this._persistNetConfig();
  }
  async updateDisableUdpHolePunching(value) {
    this.networkConfigState.disableUdpHolePunching = value;
    await this._persistNetConfig();
  }
  async updateDisableTcpHolePunching(value) {
    this.networkConfigState.disableTcpHolePunching = value;
    await this._persistNetConfig();
  }
  async updateDisableSymHolePunching(value) {
    this.networkConfigState.disableSymHolePunching = value;
    await this._persistNetConfig();
  }
  async updateDataCompressAlgo(value) {
    this.networkConfigState.dataCompressAlgo = value;
    await this._persistNetConfig();
  }
  async updateBindDevice(value) {
    this.networkConfigState.bindDevice = value;
    await this._persistNetConfig();
  }
  async updateEnableKcpProxy(value) {
    this.networkConfigState.enableKcpProxy = value;
    await this._persistNetConfig();
  }
  async updateTcpWhitelist(value) {
    this.networkConfigState.tcpWhitelist = value;
    await this._persistNetConfig();
  }
  async updateUdpWhitelist(value) {
    this.networkConfigState.udpWhitelist = value;
    await this._persistNetConfig();
  }
  async getAutoSetMTU() {
    const settings = await this._getSettings();
    return settings.autoSetMTU !== false;
  }
  async setAutoSetMTU(value) {
    const settings = await this._getSettings();
    await this._saveSettings({ ...settings, autoSetMTU: value });
  }

  /* ---------- 应用设置（AllSettings 单例 id=1） ---------- */
  async _getSettings() {
    const rows = await db.listAll('all_settings');
    let row = rows.find((r) => r.id === 1);
    if (!row) {
      row = { id: 1 };
      await db.putRow('all_settings', row);
    }
    return row;
  }

  async _saveSettings(row) {
    await db.putRow('all_settings', { ...row, id: 1 });
  }

  async _initAppSettings() {
    let s = await this._getSettings();
    let migrated = false;
    /* downloadAccelerate 迁移：已下线的加速源（gh.xmly.dev / ghfast.top 等）
     * 一律重置为 auto（auto 会测速后落到唯一保留的 gh-proxy.org） */
    if (
      typeof s.downloadAccelerate === 'string' &&
      s.downloadAccelerate !== 'auto' &&
      !MIRRORS.includes(s.downloadAccelerate)
    ) {
      s.downloadAccelerate = 'auto';
      migrated = true;
    }
    /* userListStyle 迁移（-1 时由 userListSimple 推导） */
    if (s.userListStyle == null || s.userListStyle === -1) {
      s.userListStyle = s.userListSimple === false ? 1 : 0;
      migrated = true;
    }
    if (migrated) await this._saveSettings(s);

    this.playerState.playerName =
      s.playerName != null && s.playerName !== '' ? s.playerName : localHostname();
    this.playerState.listenList = s.listenList || [
      'tcp://0.0.0.0:0',
      'udp://0.0.0.0:0',
    ];
    this.vpnState.customVpn = s.customVpn || [];
    this.displayState.userListStyle = s.userListStyle ?? 0;
    this.displayState.sortOption = s.sortOption ?? 0;
    this.displayState.sortOrder = s.sortOrder ?? 0;
    this.displayState.displayMode = s.displayMode ?? 0;
    this.startupState.startup = s.startup === true;
    this.startupState.startupMinimize = s.startupMinimize === true;
    this.startupState.startupAutoConnect = s.startupAutoConnect === true;
    this.updateState.beta = s.beta === true;
    this.updateState.autoCheckUpdate = s.autoCheckUpdate !== false;
    this.updateState.downloadAccelerate = s.downloadAccelerate || 'auto';
    // 启动时不恢复持久化的"已知最新版"——更新弹窗只在本次检查真的
    // 发现有更新时才出现（Alpha 测试版曾因此弹旧版的更新提示）。
    this.updateState.latestVersion = null;
    this.windowState.closeMinimize = s.closeMinimize !== false;
    this.appSettingsState.enableConnectionNotification =
      s.enableConnectionNotification !== false;
    this.appSettingsState.autoRetryOnFailure = s.autoRetryOnFailure !== false;
    this.appSettingsState.maxRetryCount = s.maxRetryCount ?? 3;
    this.appSettingsState.reduceAnimationUpdates =
      s.reduceAnimationUpdates === true;
    this.appSettingsState.liquidGlass = s.liquidGlass === true;
    this.appSettingsState.experimentalFeatures = s.experimentalFeatures === true;

    /* 自定义背景（v2.6）：Tauri = 磁盘文件（astralbg:// 自定义协议服务，
     * SoftwareSettingsPage 分块写入）；兼容 v2.5 及更早存于 app_assets 的
     * data URL —— 后台迁移为磁盘文件。浏览器预览为会话级。 */
    try {
      if (isTauri()) {
        const { invoke, convertFileSrc } = await import('@tauri-apps/api/core');
        const info = await invoke('custom_background_info');
        if (info && info.version != null) {
          this.appSettingsState.customBackground =
            convertFileSrc('bg', 'astralbg') + '?v=' + info.version;
        } else {
          const assets = await db.listAll('app_assets');
          const asset = assets.find((r) => r.id === 1);
          if (typeof asset?.image === 'string' && asset.image.startsWith('data:image/')) {
            void this._migrateLegacyBackground(asset.image); // 异步迁移，不阻塞启动
          }
        }
      }
    } catch (e) {
      console.warn('自定义背景加载失败:', e);
    }

    /* 同步关闭行为到 Tauri 窗口层 */
    this._syncCloseMinimize(this.windowState.closeMinimize);
  }

  async _persistSettings(patch) {
    const s = await this._getSettings();
    await this._saveSettings({ ...s, ...patch });
  }

  async updatePlayerName(name) {
    this.playerState.playerName = name;
    await this._persistSettings({ playerName: name });
  }
  async updateListenList(list) {
    this.playerState.listenList = list;
    await this._persistSettings({ listenList: list });
  }
  async addListen(value) {
    await this.updateListenList([...this.playerState.listenList, value]);
  }
  async updateListen(index, value) {
    const list = [...this.playerState.listenList];
    list[index] = value;
    await this.updateListenList(list);
  }
  async deleteListen(index) {
    const list = [...this.playerState.listenList];
    list.splice(index, 1);
    await this.updateListenList(list);
  }
  async updateCustomVpn(list) {
    this.vpnState.customVpn = list;
    await this._persistSettings({ customVpn: list });
  }
  async setUserListStyle(v) {
    this.displayState.userListStyle = v;
    await this._persistSettings({ userListStyle: v });
  }
  async setDisplayMode(v) {
    this.displayState.displayMode = v;
    await this._persistSettings({ displayMode: v });
  }
  async setSortOption(v) {
    this.displayState.sortOption = v;
    await this._persistSettings({ sortOption: v });
  }
  async setSortOrder(v) {
    this.displayState.sortOrder = v;
    await this._persistSettings({ sortOrder: v });
  }
  async updateStartup(v) {
    // 系统设置成功后才更新 UI/数据库，失败时开关不假装已生效。
    if (isTauri()) {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('set_startup', {
        enable: v,
        minimize: this.startupState.startupMinimize,
      });
    }
    this.startupState.startup = v;
    await this._persistSettings({ startup: v });
  }
  async updateStartupMinimize(v) {
    if (isTauri() && this.startupState.startup) {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('set_startup', { enable: true, minimize: v });
    }
    this.startupState.startupMinimize = v;
    await this._persistSettings({ startupMinimize: v });
  }
  async updateStartupAutoConnect(v) {
    this.startupState.startupAutoConnect = v;
    await this._persistSettings({ startupAutoConnect: v });
  }
  async updateBeta(v) {
    this.updateState.beta = v;
    await this._persistSettings({ beta: v });
  }
  async updateAutoCheckUpdate(v) {
    this.updateState.autoCheckUpdate = v;
    await this._persistSettings({ autoCheckUpdate: v });
  }
  async updateDownloadAccelerate(v) {
    this.updateState.downloadAccelerate = v;
    await this._persistSettings({ downloadAccelerate: v });
  }
  async updateLatestVersion(v) {
    this.updateState.latestVersion = v;
    await this._persistSettings({ latestVersion: v });
  }
  async updateCloseMinimize(v) {
    this.windowState.closeMinimize = v;
    await this._persistSettings({ closeMinimize: v });
    this._syncCloseMinimize(v);
  }

  /** 同步关闭行为到 Tauri 窗口层（Tauri 模式生效） */
  _syncCloseMinimize(v) {
    if (!isTauri()) return;
    import('@tauri-apps/api/core')
      .then(({ invoke }) => invoke('set_close_minimize', { value: v }))
      .catch(() => {});
  }
  async updateEnableConnectionNotification(v) {
    this.appSettingsState.enableConnectionNotification = v;
    await this._persistSettings({ enableConnectionNotification: v });
  }
  async updateAutoRetryOnFailure(v) {
    this.appSettingsState.autoRetryOnFailure = v;
    await this._persistSettings({ autoRetryOnFailure: v });
  }
  async updateMaxRetryCount(v) {
    this.appSettingsState.maxRetryCount = v;
    await this._persistSettings({ maxRetryCount: v });
  }
  async updateReduceAnimationUpdates(v) {
    this.appSettingsState.reduceAnimationUpdates = v;
    await this._persistSettings({ reduceAnimationUpdates: v });
  }
  async updateLiquidGlass(v) {
    this.appSettingsState.liquidGlass = v;
    await this._persistSettings({ liquidGlass: v });
  }
  async updateExperimentalFeatures(v) {
    this.appSettingsState.experimentalFeatures = v === true;
    await this._persistSettings({ experimentalFeatures: this.appSettingsState.experimentalFeatures });
    if (!this.appSettingsState.experimentalFeatures && this.bgmState.desktopLyricsEnabled) {
      await this.updateDesktopLyricsEnabled(false);
    }
  }


  /* ---------- 背景音乐（BGM） ----------
   * 音频文件本体经 bgm_write_* 命令落在 app_data_dir/bgm/<uuid>.<ext>，
   * 由 astralbgm:// 协议回放；歌单元数据（名称/顺序）在 bgm_playlist 表，
   * 开关/音量/当前曲目在 all_settings。播放逻辑见 BgmPlayer.svelte。 */
  async _initBgm() {
    const s = await this._getSettings();
    this.bgmState.enabled = s.bgmEnabled === true;
    this.bgmState.lyricCapsuleEnabled = s.lyricCapsuleEnabled !== false;
    this.bgmState.smtcEnabled = s.smtcEnabled !== false;
    this.bgmState.playbackMode = ['sequence', 'random', 'loop'].includes(s.playbackMode) ? s.playbackMode : 'sequence';
    this.bgmState.musicQuality = ['standard', 'medium', 'high', 'lossless', 'hires'].includes(s.musicQuality) ? s.musicQuality : 'high';
    for (const platform of ['netease', 'qq', 'kugou']) {
      const quality = s.musicQualityByPlatform?.[platform];
      this.bgmState.musicQualityByPlatform[platform] = QUALITY_PROFILES[platform].some((option) => option.value === quality) ? quality : this.bgmState.musicQuality;
    }
    this.bgmState.desktopLyricsEnabled = s.desktopLyricsEnabled === true;
    this.bgmState.desktopLyricsClickThrough = s.desktopLyricsClickThrough === true;
    if (/^#[0-9a-f]{6}$/i.test(s.desktopLyricsTextColor || '')) this.bgmState.desktopLyricsTextColor = s.desktopLyricsTextColor.toUpperCase();
    if (/^#[0-9a-f]{6}$/i.test(s.desktopLyricsAuxColor || '')) this.bgmState.desktopLyricsAuxColor = s.desktopLyricsAuxColor.toUpperCase();
    /* 歌词窗口加载完成后补发颜色与鼠标穿透设置（主窗口握手） */
    if (isTauri()) {
      try {
        const { listen } = await import('@tauri-apps/api/event');
        await listen('desktop-lyrics-ready', () => {
          void this.syncDesktopLyricsColors();
          void this.updateDesktopLyricsClickThrough(this.bgmState.desktopLyricsClickThrough);
        });
      } catch { /* 浏览器预览无事件系统 */ }
    }
    this.bgmState.roomShare = {
      netease: s.roomShare?.netease !== false,
      qq: s.roomShare?.qq !== false,
      kugou: s.roomShare?.kugou !== false,
    };
    this.bgmState.volume = Math.min(100, Math.max(0, Math.round(Number(s.bgmVolume ?? 60))));
    await this.refreshBgmTracks();
    const trackId = s.bgmTrackId ?? null;
    if (trackId && this.bgmState.tracks.some((t) => t.trackId === trackId)) {
      this.bgmState.trackId = trackId;
    }
  }

  async refreshBgmTracks() {
    const rows = await db.listAll('bgm_playlist');
    rows.sort((a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0));
    this.bgmState.tracks = rows;
    // 当前曲目被删除时清空选中
    if (this.bgmState.trackId != null && !rows.some((t) => t.trackId === this.bgmState.trackId)) {
      this.bgmState.trackId = null;
      this.bgmState.playing = false;
    }
  }

  async addBgmTrack(meta) {
    await db.putRow('bgm_playlist', { ...meta, id: null, sortOrder: this.bgmState.tracks.length });
    await this.refreshBgmTracks();
  }

  async removeBgmTrack(row) {
    await db.deleteRow('bgm_playlist', row.id);
    if (isTauri()) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        await invoke('bgm_delete', { id: row.trackId });
      } catch (e) {
        console.warn('删除音乐文件失败:', e);
      }
    }
    await this.refreshBgmTracks();
  }

  async reorderBgmTracks(ordered) {
    for (let i = 0; i < ordered.length; i++) {
      await db.putRow('bgm_playlist', { ...ordered[i], sortOrder: i });
    }
    await this.refreshBgmTracks();
  }

  async updateBgmEnabled(v) {
    this.bgmState.enabled = v;
    await this._persistSettings({ bgmEnabled: v });
  }

  async updateBgmVolume(v) {
    const n = Math.min(100, Math.max(0, Math.round(Number(v) || 0)));
    this.bgmState.volume = n;
    await this._persistSettings({ bgmVolume: n });
  }

  async updateLyricCapsuleEnabled(v) {
    this.bgmState.lyricCapsuleEnabled = v;
    await this._persistSettings({ lyricCapsuleEnabled: v });
  }

  async updateSmtcEnabled(v) {
    this.bgmState.smtcEnabled = v;
    await this._persistSettings({ smtcEnabled: v });
  }

  async updatePlaybackMode(mode) {
    if (!['sequence', 'random', 'loop'].includes(mode)) return;
    this.bgmState.playbackMode = mode;
    await this._persistSettings({ playbackMode: mode });
  }

  async updateMusicQuality(quality, platform = this.bgmState.onlineTrack?.platform || 'netease') {
    if (!['netease', 'qq', 'kugou'].includes(platform) || !QUALITY_PROFILES[platform]?.some((option) => option.value === quality)) return;
    this.bgmState.musicQuality = quality;
    this.bgmState.musicQualityByPlatform = { ...this.bgmState.musicQualityByPlatform, [platform]: quality };
    await this._persistSettings({ musicQuality: quality, musicQualityByPlatform: this.bgmState.musicQualityByPlatform });
  }

  musicQualityFor(platform, accountVip = null) {
    const profile = QUALITY_PROFILES[platform] || QUALITY_PROFILES.netease;
    const preferred = this.bgmState.musicQualityByPlatform[platform] || this.bgmState.musicQuality;
    const hasVip = accountVip == null ? this.bgmState.accountVip[platform] === true : accountVip === true;
    const selected = profile.find((option) => option.value === preferred && (hasVip || !option.vip));
    return (selected || profile.find((option) => !option.vip) || profile[0]).value;
  }

  async updateDesktopLyricsEnabled(enabled) {
    this.bgmState.desktopLyricsEnabled = enabled === true;
    await this._persistSettings({ desktopLyricsEnabled: this.bgmState.desktopLyricsEnabled });
    if (isTauri()) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        await invoke('set_desktop_lyrics_enabled', { enabled: this.bgmState.desktopLyricsEnabled });
        if (this.bgmState.desktopLyricsClickThrough) {
          await invoke('set_desktop_lyrics_click_through', { enabled: true });
        }
      } catch (e) {
        console.warn('桌面歌词窗口同步失败:', e);
      }
    }
  }

  async updateDesktopLyricsClickThrough(enabled) {
    this.bgmState.desktopLyricsClickThrough = enabled === true;
    await this._persistSettings({ desktopLyricsClickThrough: this.bgmState.desktopLyricsClickThrough });
    if (isTauri()) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        await invoke('set_desktop_lyrics_click_through', { enabled: this.bgmState.desktopLyricsClickThrough });
        /* 让歌词窗口同步穿透状态（开启时收起控制条） */
        await this.syncDesktopLyricsColors();
      } catch (e) {
        console.warn('桌面歌词鼠标穿透同步失败:', e);
      }
    }
  }

  async syncDesktopLyricsColors() {
    if (!isTauri()) return;
    try {
      /* 颜色与穿透状态一并下发到歌词窗口（透明 WebView 覆盖层自行渲染） */
      const { emit } = await import('@tauri-apps/api/event');
      await emit('desktop-lyrics-settings', {
        textColor: this.bgmState.desktopLyricsTextColor,
        auxColor: this.bgmState.desktopLyricsAuxColor,
        clickThrough: this.bgmState.desktopLyricsClickThrough,
      });
    } catch (e) {
      console.warn('桌面歌词颜色同步失败:', e);
    }
  }

  async updateDesktopLyricsColor(kind, color) {
    if (!/^#[0-9a-f]{6}$/i.test(color || '') || !['main', 'aux'].includes(kind)) return;
    const normalized = color.toUpperCase();
    if (kind === 'main') this.bgmState.desktopLyricsTextColor = normalized;
    else this.bgmState.desktopLyricsAuxColor = normalized;
    await this._persistSettings({
      desktopLyricsTextColor: this.bgmState.desktopLyricsTextColor,
      desktopLyricsAuxColor: this.bgmState.desktopLyricsAuxColor,
    });
    await this.syncDesktopLyricsColors();
  }

  async updateMusicShare(platform, enabled) {
    if (!['netease', 'qq', 'kugou'].includes(platform)) return;
    this.bgmState.roomShare = { ...this.bgmState.roomShare, [platform]: enabled };
    await this._persistSettings({ roomShare: this.bgmState.roomShare });
  }

  async persistBgmTrackId(trackId) {
    await this._persistSettings({ bgmTrackId: trackId });
  }

  /* ---------- 应用版本 ---------- */
  /* Tauri 模式下从应用元数据读取真实构建版本——release.yml 的
   * version 覆盖会写进 exe，关于卡与更新检查随之显示正确版本
   * （此前硬编码 2.9.60 导致正式包也显示旧版本号）。 */
  async _initVersion() {
    if (!isTauri()) return;
    try {
      const { getVersion } = await import('@tauri-apps/api/app');
      const v = await getVersion();
      if (v) this.appVersion = v;
    } catch (e) {
      console.warn('读取应用版本失败:', e);
    }
  }

  /* ---------- 自定义背景（v2.6） ----------
   * Tauri 端由磁盘文件 + astralbg:// 协议承载（写入/清除由
   * SoftwareSettingsPage 调用 bg_write_* / clear_custom_background 命令完成）；
   * 浏览器预览为 Blob URL（会话级）。此处仅维护会话状态。 */
  async updateCustomBackground(url) {
    this.appSettingsState.customBackground = url || null;
  }

  /* v2.5 data URL 背景 → 磁盘文件迁移（后台执行，失败仅警告） */
  async _migrateLegacyBackground(dataUrl) {
    try {
      const comma = dataUrl.indexOf(',');
      const baseType = dataUrl.slice(5, comma).split(';')[0];
      const ext = {
        'image/jpeg': 'jpg', 'image/png': 'png', 'image/apng': 'apng',
        'image/gif': 'gif', 'image/webp': 'webp', 'image/bmp': 'bmp',
        'image/svg+xml': 'svg', 'image/x-icon': 'ico', 'image/tiff': 'tiff',
        'image/avif': 'avif', 'image/heic': 'heic', 'image/heif': 'heif',
        'image/heic-sequence': 'heic', 'image/jxl': 'jxl',
      }[baseType];
      if (!ext) return;
      const blob = await (await fetch(dataUrl)).blob();
      const { invoke, convertFileSrc } = await import('@tauri-apps/api/core');
      await invoke('bg_write_begin', { ext });
      const CHUNK = 1 << 20;
      for (let off = 0; off < blob.size; off += CHUNK) {
        const b64 = await new Promise((resolve, reject) => {
          const r = new FileReader();
          r.onload = () => resolve(String(r.result).split(',')[1] || '');
          r.onerror = () => reject(r.error);
          r.readAsDataURL(blob.slice(off, Math.min(off + CHUNK, blob.size)));
        });
        await invoke('bg_write_append', { b64 });
      }
      const info = await invoke('bg_write_end');
      await db.deleteRow('app_assets', 1); // 迁移完成，清理旧行
      this.appSettingsState.customBackground =
        convertFileSrc('bg', 'astralbg') + '?v=' + info.version;
      console.info('自定义背景已由 data URL 迁移为磁盘文件');
    } catch (e) {
      console.warn('自定义背景迁移失败:', e);
    }
  }

  /* ---------- 防火墙 ---------- */
  async _initFirewall() {
    try {
      await this.updateFirewallStatus();
    } catch {
      this.firewallState.firewallStatus = false;
    }
  }

  async updateFirewallStatus() {
    const results = await Promise.all([
      rust.getFirewallStatus(1),
      rust.getFirewallStatus(2),
      rust.getFirewallStatus(3),
    ]);
    this.firewallState.firewallStatus = results.every(Boolean);
  }

  async setFirewall(enable) {
    this.firewallState.firewallStatus = enable;
    try {
      await rust.setFirewallStatus(1, enable);
      await rust.setFirewallStatus(2, enable);
      await rust.setFirewallStatus(3, enable);
    } catch (e) {
      await this.updateFirewallStatus();
      throw e;
    }
  }

  /* ---------- 日志捕获 ---------- */
  _initLogCapture() {
    rust.listenRustLogs((text) => {
      this.pushLog(text);
    });
  }

  pushLog(text) {
    const now = new Date();
    const pad = (n) => String(n).padStart(2, '0');
    const line = `[${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}] ${text}`;
    const logs = [...this.appSettingsState.logs, line];
    if (logs.length > 1000) logs.splice(0, logs.length - 1000);
    this.appSettingsState.logs = logs;
    /* 诊断镜像：日志同时落盘（astral-cmd.log），不依赖日志页可见性 */
    rust.frontendLog(line).catch(() => {});
  }

  clearLogs() {
    this.appSettingsState.logs = [];
  }

  /* ==================== 连接管理（ServerConnectionManager） ==================== */

  /** 连接守卫：返回 'noRoom'|'noneEnabled'|'noServers'|null */
  connectTargetIssue() {
    const room = this.roomState.selectedRoom;
    if (room == null) return 'noRoom';
    const enabledServers = this.serverState.servers.filter((s) => s.enable);
    const roomHasServers = room.servers && room.servers.length > 0;
    if (this.serverState.servers.length === 0 && !roomHasServers) return 'noServers';
    if (enabledServers.length === 0 && !roomHasServers) return 'noneEnabled';
    return null;
  }

  hasConnectTarget() {
    return this.connectTargetIssue() == null;
  }

  async isNpcapReady() {
    return rust.hasNpcapDriver();
  }

  async _tryStartupAutoConnect() {
    if (!this.startupState.startupAutoConnect || this._startupAutoConnectStarted) return;
    this._startupAutoConnectStarted = true;
    if (!this.hasConnectTarget()) {
      this.pushLog('[startup] 自动连接未执行：没有已选房间或可用服务器');
      return;
    }
    try {
      if (!(await this.isNpcapReady())) {
        this.pushLog('[startup] 自动连接未执行：Npcap 未就绪，请先手动连接并完成驱动安装');
        return;
      }
      this.pushLog('[startup] 开始自动连接已选房间');
      await this.connect({ isManual: false });
    } catch (e) {
      console.warn('自动连接失败:', e);
      this.pushLog(`[startup] 自动连接失败：${String(e?.message || e)}`);
    }
  }

  /** 服务器 URL 展开（协议开关 → proto://url，顺序固定） */
  _expandServerUrls(server) {
    const urls = [];
    const protocols = [
      ['tcp', server.tcp],
      ['faketcp', server.faketcp],
      ['udp', server.udp],
      ['ws', server.ws],
      ['wss', server.wss],
      ['quic', server.quic],
      ['wg', server.wg],
      ['txt', server.txt],
      ['srv', server.srv],
      ['http', server.http],
      ['https', server.https],
    ];
    for (const [proto, on] of protocols) {
      if (on) urls.push(`${proto}://${server.url}`);
    }
    return urls;
  }

  /** ServerConfigBuilder.build() —— 组装 createServer 参数 */
  _buildServerConfig(room) {
    const player = this.playerState;
    const net = this.networkConfigState;

    /* 房间携带的网络配置覆盖 */
    let roomConfig = null;
    if (room.networkConfigJson && room.networkConfigJson.length > 0) {
      roomConfig = parseNetworkConfigShare(room.networkConfigJson);
    }

    /* 用户名与 IP（非法 IP 强制 DHCP） */
    let enableDhcp = roomConfig ? roomConfig.dhcp : net.dhcp;
    let specifiedIp = '';
    if (!enableDhcp) {
      const ip = net.ipv4 || '';
      if (!ip || ip === '0.0.0.0' || !isValidIpAddress(ip, { excludeLoopback: false })) {
        enableDhcp = true;
        specifiedIp = '';
      } else {
        specifiedIp = ip;
      }
    }

    /* 服务器 URL 合并：房间服务器在前，全局启用去重 */
    const enabledServers = this.serverState.servers.filter((s) => s.enable);
    const globalUrls = enabledServers.flatMap((s) => this._expandServerUrls(s));
    const roomUrls = room.servers || [];
    const severurl = roomUrls.length > 0
      ? [...roomUrls, ...globalUrls.filter((u) => !roomUrls.includes(u))]
      : globalUrls;

    /* 监听列表（过滤 [::]） */
    const onurl = (player.listenList || []).filter((l) => !l.includes('[::]'));

    /* 网段 */
    const cidrs = (this.vpnState.customVpn || []).filter((c) => isValidCIDR(c));

    const pick = (roomVal, stateVal) => (roomVal != null ? roomVal : stateVal);

    const flag = {
      defaultProtocol: roomConfig?.defaultProtocol || net.defaultProtocol,
      devName: 'astral',
      enableEncryption: pick(roomConfig?.enableEncryption, net.enableEncryption),
      enableIpv6: net.enableIpv6,
      mtu: net.mtu,
      latencyFirst: pick(roomConfig?.latencyFirst, net.latencyFirst),
      enableExitNode: net.enableExitNode,
      noTun: pick(roomConfig?.noTun, net.noTun),
      useSmoltcp: net.useSmoltcp,
      relayNetworkWhitelist: '*',
      disableP2p: pick(roomConfig?.disableP2p, net.disableP2p),
      enableUdpBroadcastRelay: net.enableUdpBroadcastRelay,
      relayAllPeerRpc: net.relayAllPeerRpc,
      disableUdpHolePunching: pick(
        roomConfig?.disableUdpHolePunching,
        net.disableUdpHolePunching
      ),
      disableTcpHolePunching: pick(
        roomConfig?.disableTcpHolePunching,
        net.disableTcpHolePunching
      ),
      disableSymHolePunching: pick(
        roomConfig?.disableSymHolePunching,
        net.disableSymHolePunching
      ),
      multiThread: net.multiThread,
      dataCompressAlgo: pick(roomConfig?.dataCompressAlgo, net.dataCompressAlgo),
      bindDevice: pick(roomConfig?.bindDevice, net.bindDevice),
      enableKcpProxy: pick(roomConfig?.enableKcpProxy, net.enableKcpProxy),
      disableKcpInput: net.disableKcpInput,
      disableRelayKcp: net.disableRelayKcp,
      proxyForwardBySystem: net.proxyForwardBySystem,
      acceptDns: net.acceptDns,
      privateMode: net.privateMode,
      enableQuicProxy: net.enableQuicProxy,
      disableQuicInput: net.disableQuicInput,
      socks5Port: net.enableSocks5 ? net.socks5Port : 0,
      tcpWhitelist: net.tcpWhitelist,
      udpWhitelist: net.udpWhitelist,
    };

    return {
      username: player.playerName || 'player',
      enableDhcp,
      specifiedIp,
      roomName: room.roomName,
      roomPassword: room.password,
      severurl,
      onurl,
      cidrs,
      forwards: [],
      flag,
    };
  }

  /**
   * 发起连接。
   * @returns {Promise<boolean|null>} true 成功 / false 失败 / null 用户取消
   */
  /** 所有平台统一使用多实例连接服务。 */
  async connect({ isManual = true } = {}) {
    const { roomConnections } = await import('./RoomConnections.svelte');
    return roomConnections.connectRoom(this.roomState.selectedRoom);
  }

  async cancelConnection() {
    const { roomConnections } = await import('./RoomConnections.svelte');
    return roomConnections.disconnectRoom();
  }

  async disconnect({ silent = false } = {}) {
    const { roomConnections } = await import('./RoomConnections.svelte');
    return roomConnections.disconnectRoom();
  }

  /* ==================== 服务器状态检测 ==================== */
  startServerStatusCheck() {
    this.serverStatusState.startPeriodicCheck(
      this.serverState.servers,
      30000,
      pingHost
    );
  }
  stopServerStatusCheck() {
    this.serverStatusState.stopPeriodicCheck();
  }

  /* ==================== 更新检查（UpdateChecker） ==================== */
  async checkForUpdates({ beta = this.updateState.beta } = {}) {
    try {
      const controller = new AbortController();
      const timer = setTimeout(() => controller.abort(), 15000);
      const resp = await fetch(RELEASES_URL, {
        headers: {
          Accept: 'application/vnd.github.v3+json',
          'User-Agent': 'astral',
        },
        signal: controller.signal,
      });
      clearTimeout(timer);
      if (!resp.ok) {
        return { kind: 'failed', error: `无法获取最新版本信息 (HTTP ${resp.status})` };
      }
      const releases = await resp.json();
      let release = releases.find((r) => !r.draft);
      if (!beta) {
        release = releases.find((r) => !r.draft && !r.prerelease);
      }
      if (!release) {
        return { kind: 'failed', error: '无法获取最新版本信息' };
      }
      const latest = (release.tag_name || '').replace(/^v/, '');
      const current = this.appVersion;
      const shouldUpdate = this._versionGreaterThan(latest, current);
      await this.updateLatestVersion(shouldUpdate ? latest : null);
      return {
        kind: shouldUpdate ? 'updateAvailable' : 'upToDate',
        version: latest,
        releaseNotes: release.body || '新版本已发布',
        releasePage: release.html_url || RELEASE_PAGE,
        releaseInfo: release,
      };
    } catch (e) {
      return { kind: 'failed', error: `检查更新时发生错误: ${e}` };
    }
  }

  _versionGreaterThan(a, b) {
    /* a = latest（发布版），b = current（可能是 Alpha 测试版）。
     * numeric 不同按数字比；相等时仅当 latest 是正式版且 current 是
     * prerelease（Alpha 等到了对应的正式发布）才提示更新——
     * Alpha 测试版领先于已发布的正式版时不误报。 */
    const pa = a.split('-');
    const pb = b.split('-');
    const va = pa[0].split('.').map(Number);
    const vb = pb[0].split('.').map(Number);
    for (let i = 0; i < 3; i++) {
      if ((va[i] || 0) !== (vb[i] || 0)) return (va[i] || 0) > (vb[i] || 0);
    }
    return pb.length > 1 && pa.length <= 1;
  }

  /* 下载加速（GitHubProxySelector） */
  async resolveAcceleratedUrl(rawUrl) {
    const mode = this.updateState.downloadAccelerate;
    if (!mode) return rawUrl; // 关闭：直连
    if (mode === 'auto') {
      /* 测速缓存 1 小时 */
      const cached = this._speedCache;
      if (cached && Date.now() - cached.at < 3600000) {
        return cached.prefix + rawUrl;
      }
      let best = null;
      let bestTime = Infinity;
      for (const mirror of MIRRORS) {
        const t = await this._probeSpeed(mirror);
        if (t != null && t < bestTime) {
          bestTime = t;
          best = mirror;
        }
      }
      if (best) {
        this._speedCache = { at: Date.now(), prefix: best };
        return best + rawUrl;
      }
      return rawUrl;
    }
    /* 手动前缀 */
    let prefix = mode;
    if (!prefix.endsWith('/')) prefix += '/';
    return prefix + rawUrl;
  }

  async _probeSpeed(prefix) {
    try {
      const start = performance.now();
      const controller = new AbortController();
      const timer = setTimeout(() => controller.abort(), 6000);
      await fetch(prefix + SPEED_TEST_URL.replace('https://', ''), {
        method: 'HEAD',
        signal: controller.signal,
        mode: 'no-cors',
      }).catch(() => {});
      clearTimeout(timer);
      return performance.now() - start;
    } catch {
      return null;
    }
  }
}

/* 单例 */
export const sm = new ServiceManager();
</script>
