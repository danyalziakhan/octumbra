export type Values = Record<string, string>
export type Tab = 'Play' | 'Settings' | 'Benchmark' | 'Saves' | 'Mods' | 'System'
export type ProcessKind = 'play' | 'shaders' | 'profile'
export type SettingsTab = 'graphics' | 'display' | 'controls' | 'game' | 'launcher' | 'advanced' | 'keybinds' | 'buttons' | 'version'
export type SprintMode = 'click' | 'hold' | 'tap' | 'holda'
export type PromptStyle = 'auto' | 'keys' | 'xbox' | 'playstation'
export type AutoCenterMode = 'delay' | 'off' | 'on'
export type LogFilter = 'all' | 'game' | 'shaders' | 'launcher' | 'problems'
export type Theme = 'dark' | 'light'

export interface Paths {
  gameDir: string
  larpExe: string
  dataDir: string
  cacheDir: string
  bindings: string
  shaderReplace: string
  modsDir: string
}

export interface LaunchOptions {
  console: string
  resolution: string
  skipIntro: boolean
  streamBudget: number | null
  cardBudget: number | null
  keptMipsMb: number | null
  ultimateEdition: boolean
  bonusPack: boolean
  dlssPreset: string
  rrPreset: string
  dlssInt8: string
  rrInt8: string
  rt: string
  subrenderWorkers: number
  lazyPipelines: boolean
  prepareMode: 'full' | 'balanced' | 'fast'
  hidePipelineBanner: boolean
  autoMinimize: boolean
  autoRuntimes: boolean
  gameLanguage: string
  ultrawide: boolean
  disableNativeMods: boolean
  noLetterbox: boolean
  allowTearing: boolean
  vsync: boolean
  asyncCompute: boolean
  steadierSound: boolean
  weatherFix: boolean
  rainFix: boolean
  gpuCrashDiagnostics: boolean
  gpuCrashAuto: boolean
  dsInput: 'auto' | 'native' | 'sdl'
  dsTriggers: boolean
  dsTriggerStrength: string
  dsLightbar: string
  dsHaptics: boolean
  dstorageCacheGb: number | null
  useMfgUnlocker: boolean
  mfgUnlocker: string
  /** 'last', 'primary' or the id of a display. */
  gameDisplay: string
  gameDisplayName: string
  /** As typed. Wrong ones are kept and stop the game from starting. */
  extraVariables: string
}

export interface ExtraVariablesCheck {
  error: string | null
  /** What the variables cost at the next start. */
  note: string | null
  /** Those that a shader preparation depends on. */
  prepares: string
}

export interface PlatformFacts {
  requiredChecks: string[]
  dataDir: string
  actions: string[]
  runtimeDir: string | null
  core: string
}

export interface Config {
  rainFixDefaultV090: boolean
  rememberWindowState: boolean
  paths: Paths
  launch: LaunchOptions
  theme: Theme
}

export interface Definition {
  key: string
  label: string
  description: string
  choices: string[]
  defaultDetail: string | null
  /** The choice of a player who never chose one. Null where it follows the card or another setting. */
  startChoice?: string | null
  advanced: boolean
  /** Of an engine tweak: its level on Series S, on Series X and PS5, and on PS5 Pro. */
  consoleLevels: [string, string, string] | null
  launchOnly: boolean
}

export interface CoreMismatch {
  launcherBuild: string
  selectedBuild: string
  selected: string
  bundled: string | null
}

export interface RuntimeStatus {
  packages: Package[]
  mismatch: CoreMismatch | null
}

export interface Bootstrap {
  platform: PlatformFacts
  startupStatus: import('./api/diagnostics').DiagnosticStatus | null
  firstRun: boolean
  config: Config
  configPath: string
  defaultLaunch: LaunchOptions
  extraVariables: ExtraVariablesCheck
  singleKeyActions: string[]
  definitions: Definition[]
  notice: string | null
}

export interface GameDisplay {
  id: string
  device: string
  name: string
  width: number
  height: number
  primary: boolean
  number: number
}

export interface Hardware {
  /** Of the display the game opens on. */
  displayWidth?: number
  displayHeight?: number
  arch: 'turing' | 'ampere' | 'ada' | 'blackwell' | 'rdna2' | 'rdna3' | 'rdna4' | 'arc' | 'unknown'
  gpu: string | null
  vendorId: number | null
  vramBytes: number | null
  driverVersion?: string
  additionalAdapters?: { gpu: string, vramBytes: number, driverVersion?: string }[]
  logicalCores: number
  os: string
}

export interface ProcessStatus {
  kind: ProcessKind
  active: boolean
  message: string
  done: number | null
  total: number | null
  failed: boolean
  cancelled: boolean
  startupError: 'agility' | 'gameBuild' | 'enhancedBarriers' | { d3d12: number } | null
}

export interface LogLine {
  source: string
  text: string
}

export interface Package {
  id: string
  title: string
  detail: string
  folder: string
  status: 'Verified' | 'Installed' | 'Missing'
  missing: string[]
  mismatched: string[]
}

export interface RuntimeProgress {
  id: string
  message: string
  bytes: number
  total: number | null
}

export interface PathCheckState {
  version?: string
  state: 'ok' | 'missing' | 'optional' | 'error'
  detail: string
}

export interface LiveTelemetry {
  startedAt: number | null
  fps: number | null
  frameMs: number | null
  hasIntervalTotal?: boolean
}

export interface Bindings {
  /** bindings.ini `Enabled`; false when the user turned VODKA's mouse & keyboard off (e.g. for TrueKeys). Not editable in the UI, only round-tripped. */
  enabled: boolean
  sensitivity: number
  nativeAim: boolean
  aimSensitivity: number
  invertY: boolean
  menuMouse: boolean
  prompts: PromptStyle
  keyboardDriving: boolean
  vehicleAutoCenter: AutoCenterMode
  /** bindings.ini `GasRiseMs`: milliseconds for held keyboard gas to reach full throttle; 0 is off. */
  gasRiseMs: number
  nativeActions: boolean
  aircraftBumperYaw: boolean
  aircraftTenkeyless: boolean
  autoPadLayout: boolean
  wheelWeaponSwitch: boolean
  sprintMode: SprintMode
  keys: Record<string, string[]>
}

export interface BindingsPayload {
  source: { path: string; digest: string | null }
  bindings: Bindings | null
  error: string | null
}

export interface SetupCheck {
  id: string
  title: string
  status: 'ok' | 'warn' | 'bad' | 'info'
  detail: string
  fix?: string | null
  admin: boolean
  reboot: boolean
  /** Label of a button that opens the exact preview of a reversible change. */
  review?: string | null
  /** VODKA's earlier change is still in place and can be undone. */
  restore?: boolean
  /** A change waits for a restart of Windows. */
  pendingRestart?: boolean
  /** Key of the manual steps for this row. */
  guide?: string | null
}

export interface PagefilePreview {
  token: string
  kind: 'append' | 'convert' | 'restore'
  target: string
  targetFreeGb: string | null
  /** `null`: the registry value does not exist. */
  before: string[] | null
  after: string[] | null
  changed: number[]
  notes: string[]
}

export interface DxrPreview {
  token: string
  kind: 'apply' | 'restore'
  app: string
  exe: string
  profile: string
  prior: 'localOff' | 'inherited'
}

export type SetupPreview = PagefilePreview | DxrPreview

export interface SetupOutcome {
  outcome: string
  code: number | null
}

export interface SaveSource {
  dataDir: string
  label: string
  /** Only those the game shows. */
  slots: number
  otherProfiles: number
  newest: number
  /** The folder in use has no saves that an import would replace. */
  importable: boolean
  /** False for a folder used before on a network or removable drive. */
  checked: boolean
}
