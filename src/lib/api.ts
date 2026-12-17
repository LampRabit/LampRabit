import { invoke } from "@tauri-apps/api/core";

export type ServiceKind = "apache" | "nginx" | "caddy" | "frankenphp" | "tomcat" | "postgres" | "pgadmin" | "mongodb" | "clickhouse" | "neo4j" | "meilisearch" | "typesense" | "rustfs" | "ollama" | "minio" | "elasticsearch" | "opensearch" | "n8n" | "rabbitmq" | "mariadb" | "mailpit" | "redis" | "memcached" | "mysql"
  // A service that exists only as a manifest (not built in) has an id of its own.
  | (string & {});
export type Server = "apache" | "nginx" | "caddy" | "frankenphp";
export const allServers: Server[] = ["apache", "nginx", "caddy", "frankenphp"];
export type ServiceState = "stopped" | "starting" | "running" | "stopping" | "error";
export type Runtime =
  | "apache"
  | "nginx"
  | "php"
  | "mariadb"
  | "mailpit"
  | "adminer"
  | "phpmyadmin"
  | "ngrok"
  | "cloudflared"
  | "redis"
  | "composer"
  | "mysql"
  | "phpredisadmin"
  | "memcached"
  | "caddy"
  | "java"
  | "tomcat"
  | "frankenphp"
  | "postgres"
  | "python"
  | "phppgadmin"
  | "pgadmin"
  | "mongodb"
  | "mongosh"
  | "mongotools"
  | "compass"
  | "sqlite"
  | "clickhouse"
  | "neo4j"
  | "meilisearch"
  | "typesense"
  | "rustfs"
  | "ollama"
  | "minio"
  | "elasticsearch"
  | "opensearch"
  | "n8n"
  | "rabbitmq"
  | "erlang"
  | "go"
  | "rust"
  | "maven"
  | "gradle"
  | "git"
  | "bun"
  | "deno"
  | "uv"
  | "conda"
  // The runtime of a service that exists only as a manifest.
  | (string & {});
// Labels come from the backend's catalog (catalog.rs), loaded once before the first render
// (loadLabels), so a runtime is named in one place. An id the catalog doesn't name shows as
// itself rather than as "undefined".
const labels: Record<string, string> = {};
const byId = new Proxy(labels, { get: (target, key) => (typeof key === "string" ? (target[key] ?? key) : undefined) });
export const runtimeLabels = byId as Record<Runtime, string>;
export const serviceLabels = byId as Record<ServiceKind, string>;

/** A database a client opens, from its manifest's `opens:`. */
export interface Opens {
  service: ServiceKind;
  /** Added to the client's address: `{port}` the server's port, `{index}` its place among the installed ones. */
  path: string;
  /** Added after `path` to open one database (`{db}`). */
  database: string | null;
}

/** A database client: what it opens, and the port it serves its own page on (KarotX, pgAdmin). */
export interface DbClient {
  tool: Runtime;
  opens: Opens[];
  uiPort: string | null;
}

// Database clients and each service's main port, from the same catalog as the labels, in the
// Services page's order (KarotX, LampRabit's own client, first).
export const dbClients: DbClient[] = [];
export const mainPorts: Record<string, string> = {};

/** Fills the labels, database clients and ports from a catalog. */
export function applyCatalog(catalog: RuntimeCatalog) {
  for (const r of catalog.runtimes) {
    labels[r.id] = r.label;
    if (r.ports[0]) mainPorts[r.id] = r.ports[0].key;
  }
  const order = catalog.groups.flatMap((g) => g.items as string[]);
  const at = (id: string) => (order.includes(id) ? order.indexOf(id) : order.length);
  const clients = catalog.runtimes.filter((r) => r.opens.length > 0).sort((a, b) => at(a.id) - at(b.id));
  dbClients.splice(0, dbClients.length, ...clients.map((r) => ({ tool: r.id, opens: r.opens, uiPort: r.uiPort })));
}

/** Fills runtimeLabels, serviceLabels and the database clients from the backend; call before rendering. */
export async function loadLabels() {
  applyCatalog(await invoke<RuntimeCatalog>("runtime_info"));
}

export interface UpdateNotice {
  runtime: Runtime;
  installed: string;
  release: Release;
}

export interface ExtInfo {
  name: string;
  kind: "bundled" | "extra";
  description: string | null;
  enabled: boolean;
  installed: boolean;
  available: string | null;
  note: string | null;
}

export type TunnelProvider = "ngrok" | "cloudflare" | "cloudflare-domain";

/** A saved ngrok authtoken: its name and last four characters, never the token. */
export interface NgrokToken {
  id: string;
  label: string;
  last4: string;
  /** Shares use it unless another is picked. */
  default: boolean;
}

export interface Tunnel {
  id: string;
  provider: TunnelProvider;
  site: string | null;
  target: string;
  url: string | null;
  status: "starting" | "online" | "error";
  error: string | null;
}

export interface Release {
  runtime: Runtime;
  version: string;
  url: string;
  sha256: string | null;
  archive: "zip" | "targz";
  label: string | null;
}

/** A Services group, from the backend; items are runtime ids plus "node" and "tunnels". */
export interface ServiceGroup {
  id: string;
  title: string;
  blurb: string;
  items: string[];
}

/** What the backend says about a runtime: its place on Services and what it needs. */
export interface RuntimeInfo {
  id: Runtime;
  label: string;
  blurb: string;
  source: string;
  /** Why it can't be installed on this OS, when it can't. */
  unavailable: string | null;
  needs: string[];
  suggests: Runtime[];
  /** Ports of a service that isn't built in, edited on its Settings card. */
  ports: PortField[];
  /** Added by the user from a file, so it can be removed. */
  local: boolean;
  /** Its web interface's port name (served at its .test domain). */
  uiPort: string | null;
  /** A page of its own to open from its card: a console, a query page. */
  open: { label: string; port: string; path: string } | null;
  /** Other words it's found by, and its documentation. */
  keywords: string[];
  docs: string | null;
  /** A web tool (PHP pages served under its own .test domain). */
  tool: boolean;
  /** Its data folder is a storage folder the user may move (RustFS, MinIO). */
  storage: boolean;
  /** The databases it's a client for. */
  opens: Opens[];
}

export interface ConfigFileInfo {
  label: string;
  path: string;
  /** Not yet: it's written when the service starts. */
  exists: boolean;
}

/** What a service file does, for the user to approve before it's added (manifest.rs `Review`). */
export interface ServiceReview {
  id: string;
  name: string;
  blurb: string;
  category: string;
  homepage: string | null;
  revision: number;
  unavailable: string | null;
  downloads: string | null;
  checksum: string | null;
  program: string | null;
  args: string[];
  /** A command-line tool's commands on PATH: "bunx → {{home}}/bun{{exe}} x". */
  commands: string[];
  files: string[];
  /** Each port's label and default. */
  ports: [string, number][];
  needs: string[];
}

export interface ServiceFile {
  review: ServiceReview;
  /** A service the user added earlier has this id: adding updates it. */
  replaces: boolean;
}

export interface PortField {
  /** Its key in `ports.services`. */
  key: string;
  /** What it's for ("HTTP", "Console"); null for a service's only port. */
  label: string | null;
  hint: string | null;
  default: number;
}

export interface RuntimeCatalog {
  groups: ServiceGroup[];
  runtimes: RuntimeInfo[];
  /** The setup guide's stacks (php, laravel…) and the runtimes each installs, from the service files. */
  recommended: Record<string, string[]>;
}

/** How one need of a runtime version gets met before it's installed. */
export type RequirementAction =
  | { kind: "ready"; version: string }
  | { kind: "activate"; version: string }
  | { kind: "install"; release: Release }
  | { kind: "installNode"; version: string }
  | { kind: "useNode"; version: string }
  | { kind: "unavailable"; reason: string };

/** Git (git.rs): a project's repository through the git command. */
export interface GitFile {
  path: string;
  /** The old path of a rename. */
  from: string | null;
  /** Index side: " " unchanged, M A D R C T, "?" untracked. */
  staged: string;
  /** Working-tree side. */
  unstaged: string;
  conflicted: boolean;
}

export interface GitStatus {
  repo: boolean;
  branch: string | null;
  head: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  files: GitFile[];
  operation: "merge" | "rebase" | "cherry-pick" | "revert" | null;
  identity: { name: string | null; email: string | null; local: boolean };
  remotes: { name: string; url: string; pushUrl: string | null }[];
}

/** A line of git's progress for a clone, fetch, pull or push (`git-progress` event). */
export interface GitProgress {
  op: string;
  line: string;
  done: boolean;
}

export interface GitStash {
  index: number;
  message: string;
  time: number;
}

export interface GitTag {
  name: string;
  commit: string;
  subject: string;
  time: number;
}

export type GitStashAction =
  | { kind: "save"; message: string; untracked: boolean; staged?: boolean }
  | { kind: "apply"; index: number }
  | { kind: "pop"; index: number }
  | { kind: "drop"; index: number }
  | { kind: "branch"; index: number; name: string }
  | { kind: "clear" };

/** A service a project can use besides its database (binding.rs `Offer`). */
export interface ServiceOffer {
  service: Runtime;
  name: string;
  /** One service per role in a project: RustFS or MinIO for "storage". */
  role: string;
  roleLabel: string;
  installed: boolean;
  unavailable: string | null;
  /** Its lines are in the project's file already, with LampRabit's values. */
  bound: boolean;
  /** The project's .env or .env.example names its variables. */
  named: boolean;
  file: string;
  lines: [string, string][];
  /** "composer: laravel/scout", "pip: redis", added with it. */
  packages: string[];
  phpExtensions: string[];
  /** Connected from LampRabit, so Disconnect can put its lines back. */
  connected: boolean;
  /** Code for the project's own files (settings.py, pom.xml, wp-config.php), to copy: LampRabit only edits .env files. */
  snippet: { file: string; text: string } | null;
}

/** A PostgreSQL extension; `installedVersion` is set when the database has it. */
export interface PgExtension {
  name: string;
  defaultVersion: string;
  installedVersion: string | null;
  comment: string;
  schema: string | null;
}

/** A file in a stash; `untracked` when it was a new file when it was stashed. */
export interface GitStashFile extends GitCommitFile {
  untracked: boolean;
}
export type GitTagAction =
  | { kind: "create"; name: string; message: string; commit: string | null }
  | { kind: "delete"; name: string }
  | { kind: "push"; name: string; remote: string }
  | { kind: "pushAll"; remote: string }
  | { kind: "deleteRemote"; name: string; remote: string }
  | { kind: "fetch"; remote: string }
  | { kind: "branch"; name: string; branch: string };

export interface GitRepoSettings {
  pull: "merge" | "rebase" | "ff-only" | null;
  prune: boolean;
  autoSetupRemote: boolean;
}

export interface GitCommitFile {
  path: string;
  from: string | null;
  status: string;
  additions: number;
  deletions: number;
  binary: boolean;
}

export interface GitCommitDetails {
  hash: string;
  parents: string[];
  author: string;
  authorEmail: string;
  authorTime: number;
  committer: string;
  committerEmail: string;
  committerTime: number;
  refs: string;
  subject: string;
  body: string;
  files: GitCommitFile[];
}

export interface GitBranch {
  name: string;
  remote: boolean;
  current: boolean;
  upstream: string | null;
  track: string;
  time: number;
  subject: string;
}

export interface GitCommit {
  hash: string;
  short: string;
  author: string;
  email: string;
  time: number;
  refs: string;
  subject: string;
}

export type GitBranchAction =
  | { kind: "create"; branch: string; from: string | null; switch: boolean }
  | { kind: "switch"; branch: string }
  | { kind: "rename"; from: string; to: string }
  | { kind: "delete"; branch: string; force: boolean }
  | { kind: "merge"; branch: string }
  | { kind: "setUpstream"; upstream: string };

export type GitRemoteAction =
  | { kind: "add"; name: string; url: string }
  | { kind: "setUrl"; name: string; url: string }
  | { kind: "setPushUrl"; name: string; url: string | null }
  | { kind: "rename"; from: string; to: string }
  | { kind: "remove"; name: string };

/** The project doctor (doctor.rs): a problem, why it matters, and a fix to preview and run. */
export interface DoctorIssue {
  id: string;
  severity: "error" | "warning" | "info";
  title: string;
  detail: string;
  fix: { label: string; preview: string; action: { kind: string } & Record<string, unknown> } | null;
}

/** LampRabit's MCP server: the in-app HTTP server, and the assistants it can be added to. */
export interface McpStatus {
  running: boolean;
  url: string;
  token: string;
  command: string;
  args: string[];
  /** `unsupported`: it can't run a local MCP server; why, and what to use instead. */
  /** `stale`: its entry runs another program than this LampRabit (an old copy, a moved app). */
  clients: { id: string; name: string; installed: boolean; connected: boolean; stale: boolean; path: string | null; note: string | null; unsupported: string | null }[];
}

/** One component of a first-run starter stack (starterPlan). */
export interface StarterItem {
  runtime: Runtime;
  label: string;
  blurb: string;
  action: RequirementAction;
  /** Download size in bytes, when the server says. */
  size: number | null;
}

export interface Requirement {
  /** A runtime id, or "node". */
  runtime: string;
  label: string;
  why: string;
  /** "17 or newer", "3.10 to 3.14.x"; empty when any version works. */
  range: string;
  action: RequirementAction;
}

export interface InstalledRuntime {
  runtime: Runtime;
  active: string | null;
  versions: string[];
}

export interface InstallProgress {
  runtime: Runtime;
  version: string;
  stage: "downloading" | "verifying" | "extracting" | "setup" | "done" | "error";
  downloaded: number;
  total: number | null;
}

export interface ServiceInfo {
  /** Needs a lot of memory or a slow start: "Start all" leaves it out; its card or a profile starts it. */
  heavy: boolean;
  kind: ServiceKind;
  label: string;
  state: ServiceState;
  pid: number | null;
  port: number;
  version: string | null;
  installed: boolean;
  startedAt: number | null;
  /** What its menu can open, from its manifest; only that copy's own when it was installed outside LampRabit. */
  files: ServiceMenuFile[];
  /** The copy in use was installed outside LampRabit (the Ollama app): its settings aren't LampRabit's. */
  systemInstall: boolean;
  health: Health | null;
  problem: Problem | null;
  /** Running, but not started by LampRabit (the Ollama app): it can't be stopped here. */
  external: boolean;
  /** How apps connect (a URL and .env lines), from the service's manifest. */
  connection?: Connection | null;
}

/** A config file, data folder or log a service's menu opens. */
export interface ServiceMenuFile {
  role: "config" | "folder" | "log";
  /** The manifest's label, or the file's name. */
  label: string;
  path: string;
}

/** An option a service's manifest declares (`settings:`), with its current value. */
export interface ServiceOption {
  name: string;
  label: string;
  description: string | null;
  kind: "text" | "number" | "toggle" | "choice";
  options: string[];
  min: number | null;
  max: number | null;
  unit: string | null;
  default: string;
  value: string;
}

export interface Connection {
  url: string;
  env: [string, string][];
}

export interface Health {
  status: "checking" | "healthy" | "degraded";
  detail: string | null;
  checkedAt: number;
}

export interface PortOwner {
  pid: number;
  name: string;
  note: string | null;
  stoppable: boolean;
  /** The Windows service it runs as: stopping the process isn't enough. */
  service?: string | null;
}

export interface Problem {
  title: string;
  detail: string;
  fixes: string[];
  port: number | null;
  owner: PortOwner | null;
  at: number;
}

export interface PortStatus {
  key: keyof Settings["ports"];
  port: number;
  free: boolean;
  usedByService: string | null;
  owner: PortOwner | null;
}

/** Where an extra domain of a project goes: the same choices as its main domain. */
export type DomainTarget =
  | { kind: "main" }
  /** A folder in the project; "" for the one the main domain serves. */
  | { kind: "files"; root: string }
  | { kind: "port"; port: number }
  | { kind: "process"; name: string };

export interface ExtraDomain {
  host: string;
  target: DomainTarget;
}

export type RestartPolicy = "never" | "on-failure" | "always";

/** A long-running command of a project (queue worker, scheduler, Vite). */
export interface ProjectProcess {
  name: string;
  /** {port} is filled in. */
  command: string;
  /** Where it runs, relative to the project; "" for the project folder. */
  cwd: string;
  /** Where it listens, if it serves anything; also $PORT. */
  port: number | null;
  env: Record<string, string>;
  restart: RestartPolicy;
  /** Starts and stops with the project's app. */
  withApp: boolean;
  /** Starts when LampRabit starts. */
  atLaunch: boolean;
  /** A crontab line ("0 3 * * *"); "" for none. */
  schedule: string;
}

export interface Site {
  name: string;
  domain: string;
  path: string;
  /** Directory Apache serves: the project's public/ folder when it has one. */
  docroot: string;
  ssl: boolean;
  url: string;
  modified: number;
  /** Set for built-in tools rather than www/ folders. */
  tool: "adminer" | "phpmyadmin" | "phpredisadmin" | "mailpit" | null;
  proxy: string | null;
  /** The app behind `proxy` is sent the domain asked for, not its own address. */
  proxyKeepHost: boolean;
  /** How the project's process runs, once set up (or started once). */
  app: NodeApp | null;
  /** Has a package.json, so it has scripts and can run a dev server. */
  nodeProject: boolean;
  language: Language;
  /** dynamic: the domain forwards to the project's dev server; static: the web server serves the files. */
  serveMode: ServeMode;
  /** Where the domain goes right now: a port the project listens on, or null for its files. */
  route: Route | null;
  /** Every port the project's processes listen on, whoever started them. */
  ports: DetectedPort[];
  /** The port picked for the domain when there are several; null chooses automatically. */
  routePort: number | null;
  /** PHP version chosen for the site; null follows the active version. */
  php: string | null;
  server: Server;
  /** Node version from the project's .nvmrc / .node-version. */
  node: string | null;
  /** "Laravel", "WordPress", "Symfony", "PHP", "Static"…, from the project's files. */
  framework: string | null;
  /** The checked-out git branch (or short commit). */
  gitBranch: string | null;
  /** The database the project's config names. */
  database: string | null;
  /** What the project's version file asks for (Python, Java, Go, Rust). */
  versionRequest: { version: string; file: string } | null;
  /** The installed version it runs on: the request's match, else the active version. */
  languageVersion: string | null;
}

export interface NodeStatus {
  manager: "nvm-windows" | "nvm" | null;
  managerVersion: string | null;
  current: string | null;
  installed: string[];
  needsElevation: boolean;
  /** pnpm and Yarn for the default Node version, through corepack. */
  packageManagers: { id: "pnpm" | "yarn"; enabled: boolean }[];
  /** The default Node version has corepack (Node 25 and later get it from npm). */
  corepack: boolean;
}

export type DependencyManager = "composer" | "npm" | "pnpm" | "yarn" | "bun" | "deno" | "uv" | "poetry" | "pip" | "cargo" | "go" | "maven" | "gradle";

export interface DependencyPackage {
  name: string;
  /** What the manifest asks for ("^11.0"); null when it names no version. */
  wanted: string | null;
  /** The version in the installed packages or the lock file. */
  installed: string | null;
  dev: boolean;
}

/** One package manager's dependencies in a project (deps.rs). */
export interface DependencyEcosystem {
  manager: DependencyManager;
  label: string;
  manifest: string;
  lock: string | null;
  /** Whether vendor/, node_modules/ or .venv is there; null when the files can't tell. */
  installed: boolean | null;
  packages: DependencyPackage[];
  /** Packages can be added and removed with a command (not Maven and Gradle). */
  canEdit: boolean;
  install: string;
  updateAll: string | null;
  /** Why its commands can't run yet, and where to get the tool. */
  missing: string | null;
  note: string | null;
}

export interface OutdatedPackage {
  name: string;
  current: string | null;
  latest: string;
}

export type DependencyAction = "install" | "updateall" | "add" | "remove" | "update" | "upgrade";

export interface DependencyRequest {
  manager: DependencyManager;
  action: DependencyAction;
  package?: string;
  dev?: boolean;
  version?: string;
}

export interface DependencyPlan {
  label: string;
  command: string;
  /** A file change made before the command runs (pip's requirements.txt). */
  edit: string | null;
}

export interface NodeRelease {
  version: string;
  major: number;
  lts: string | null;
}

export interface NewProject {
  name: string;
  /** A template id from listTemplates. */
  template: string;
  php: string | null;
  server: Server | null;
  ssl: boolean;
  database: string | null;
  /** The server the database goes on; the default database when null. */
  engine: DbEngine | null;
  /** Values for the template's variables, by id. */
  variables: Record<string, string>;
  /** Optional steps by id: run or not. */
  optional: Record<string, boolean>;
  /** The user accepted the risky steps of a template that didn't ship with LampRabit. */
  approveRisky: boolean;
  /** Node templates, and other templates' Node steps (Laravel's frontend build). */
  node: string | null;
  packageManager: PackageManager | null;
  /** Python templates: how the environment and packages are made. */
  pythonManager?: PythonManager | null;
}

export type PythonManager = "pip" | "uv" | "conda";

export interface TemplateVariable {
  id: string;
  label: string;
  help: string | null;
  type: "text" | "choice" | "bool" | "multi";
  /** Options shown only while their `when` holds. */
  options: { value: string; label: string; when: string | null }[];
  /** multi: joins the picked values (the wizard stores them comma-separated). */
  separator: string | null;
  default: string | null;
  /** Shown only while this condition holds (same syntax as a step's if:). */
  when: string | null;
  required: boolean;
}

/** Whether a folder can hold the LampRabit folder (Settings → Move). */
export interface MoveCheck {
  problems: string[];
  size: number;
  free: number | null;
  sameDrive: boolean;
  fileSystem: string | null;
  /** What moving doesn't carry over. */
  warnings: string[];
}

/** A program that keeps the LampRabit folder busy. */
export interface Holder {
  pid: number;
  name: string;
  path: string;
}

export type DbEngine = "mariadb" | "mysql" | "postgres" | "sqlite" | "mongodb";

/** A database dump in <root>/backups/<engine>/. */
export interface Backup {
  engine: DbEngine;
  database: string;
  path: string;
  size: number;
  /** Unix time in milliseconds. */
  created: number;
}

export interface ProjectTemplate {
  id: string;
  name: string;
  description: string;
  version: number;
  icon: string | null;
  color: string | null;
  duration: string | null;
  source: "builtin" | "user";
  path: string | null;
  usesPhp: boolean;
  usesNode: boolean;
  /** Some step runs the package manager (Laravel's frontend build), so it's offered. */
  nodeSteps?: boolean;
  /** A step that always runs needs Node.js (the Laravel CLI's npm install). */
  needsNode?: boolean;
  /** Lowest Python / Java version, for templates that run on LampRabit's own. */
  python: string | null;
  java: string | null;
  go: string | null;
  rust: string | null;
  /** Command-line tools (service ids, like "laravel-cli") installed before the project is made. */
  tools?: string[];
  minPhp: string | null;
  extensions: string[];
  database: "none" | "optional" | "required";
  /** Database servers the template can set a project up for. */
  engines: DbEngine[];
  variables: TemplateVariable[];
  optionalSteps: { id: string; label: string; default: boolean; when: string | null }[];
  /** Steps needing approval (templates you added yourself). */
  risks: { step: string; heading: string; command: string; reasons: string[] }[];
  done: string | null;
}

export interface TemplateCatalog {
  templates: ProjectTemplate[];
  broken: { file: string; error: string }[];
  folder: string;
}

export interface ProjectProgress {
  name: string;
  step: string | null;
  line: string | null;
}

export interface PoolStatus {
  version: string;
  port: number;
  workers: number;
  alive: number;
}

export interface SitesInfo {
  sites: Site[];
  tools: Site[];
  tld: string;
  needsApply: boolean;
  hostsOk: boolean;
  manageHosts: boolean;
  /** null while no site uses HTTPS. */
  caTrusted: boolean | null;
  caPath: string;
  /** Folders in www that can't be served, and why. */
  unserved: { name: string; reason: string }[];
  /** Tool domains (adminer.test…) that a folder of the same name has taken. */
  shadowedTools: string[];
}

export interface LogHistory {
  lines: RawLogLine[];
  cursor: number;
}

export interface StatusEvent {
  kind: ServiceKind;
  state: ServiceState;
  message: string | null;
}

export type LogService = "apache" | "nginx" | "caddy" | "frankenphp" | "tomcat" | "postgres" | "pgadmin" | "mongodb" | "clickhouse" | "neo4j" | "meilisearch" | "typesense" | "rustfs" | "ollama" | "minio" | "elasticsearch" | "opensearch" | "n8n" | "rabbitmq" | "php" | "mariadb" | "mysql" | "mailpit" | "redis" | "memcached" | "system" | "project" | "dumps"
  // A service that exists only as a manifest logs under its own id.
  | (string & {});

/** A raw log line from a service's output or one of its log files. */
export interface RawLogLine {
  id: number;
  service: LogService;
  /** "command" is what LampRabit ran for a project, and how it ended. */
  stream: LogStream;
  line: string;
  /** For service "project": which project. */
  project?: string;
}

export type LogStream = "output" | "error" | "access" | "command";

/** What a project is written in; decides its runtime and how it's served. */
export type Language = "php" | "node" | "java" | "python" | "go" | "rust" | "static";
export type ServeMode = "dynamic" | "static";
export interface Route {
  port: number;
  /** 127.0.0.1, or [::1] for servers listening on IPv6 only. */
  host: string;
}

export interface DetectedPort extends Route {
  pid: number;
  /** node, php… */
  process: string;
  command: string;
}

export type AppMode = "command" | "file";
export type PackageManager = "npm" | "pnpm" | "yarn" | "bun";

/** How a Node project runs (Sites → Node app). */
export interface NodeApp {
  mode: AppMode;
  /** Command mode; `{port}` is filled in when it starts. */
  command: string;
  file: string;
  watch: boolean;
  port: number;
  node: string | null;
  packageManager: PackageManager | null;
  /** https://<project>.test forwards to the app. */
  serve: boolean;
}

export interface AppStatus {
  name: string;
  state: "stopped" | "starting" | "running" | "crashed";
  pid: number | null;
  port: number | null;
  since: number | null;
  node: string | null;
  exitCode: number | null;
  /** A command running for the project. */
  task: string | null;
}

export interface AppInfo {
  config: NodeApp;
  configured: boolean;
  scripts: Record<string, string>;
  detectedPackageManager: PackageManager;
  nodeVersions: string[];
  projectNode: string | null;
  framework: string | null;
  status: AppStatus;
  /** Ready-made dev server commands: Laravel's composer run dev and php artisan serve, package.json's dev scripts. */
  serveCommands: { label: string; command: string }[];
}

/** A command run for a project, from its run history. */
export interface CommandRun {
  label: string;
  command: string;
  started: number;
  durationMs: number;
  /** null when it was stopped. */
  exitCode: number | null;
}

/** A project's process (or dev server) that crashed: the "process-crashed" event. */
export interface Crash {
  name: string;
  exitCode: number | null;
  lines: string[];
  restarting: boolean;
  gaveUp: boolean;
}

export interface AppOutput {
  name: string;
  line: string;
  stream: LogStream;
}

export interface ProjectCommand {
  group: string;
  name: string;
  command: string;
  description: string | null;
  origin: "yours" | "template" | "discovered";
}

export interface ProjectCommands {
  commands: ProjectCommand[];
  problems: string[];
  sources: string[];
}

/** What the Overview shows about a project beyond the site list (project_facts). */
/** Whether a project's database can be used; from databaseStatus. */
export interface DbStatus {
  engine: "mariadb" | "mysql" | "postgres" | "sqlite";
  label: string;
  database: string;
  installed: boolean;
  running: boolean;
  /** null when it can't be told (PostgreSQL while stopped). */
  exists: boolean | null;
  /** The port the project's config connects to. */
  port: number | null;
  /** Why this server was chosen (the port it connects to, or the default). */
  reason: string | null;
  /** The other MySQL-family server, installed while this one isn't; switchProjectDatabase points the .env at it. */
  alternative: { engine: "mariadb" | "mysql"; label: string; port: number } | null;
}

export interface ProjectFacts {
  package: string | null;
  description: string | null;
  version: string | null;
  /** Installed framework version, or the declared range when not installed. */
  frameworkVersion: string | null;
  phpRequirement: string | null;
  nodeRequirement: string | null;
  /** outdated: installed, but the lock file changed since (a pull, a branch switch). */
  dependencies: { manager: string; count: number; devCount: number; installed: boolean; outdated: boolean }[];
  envFile: string | null;
  /** [key, value] pairs; secrets are never included. */
  env: [string, string][];
  git: { remote: string | null; commit: [string, string, number] | null; changes: number | null } | null;
  /** Name of the template it was created from. */
  template: string | null;
}

export interface UserCommand {
  name: string;
  run: string;
}

export interface Settings {
  rootDir: string;
  tld: string;
  ports: {
    /** The primary web server's. */
    http: number;
    https: number;
    phpFpm: number;
    /** Each web server's own ports, used while another server is the primary one. */
    nginxHttp: number;
    nginxHttps: number;
    apacheHttp: number;
    apacheHttps: number;
    caddyHttp: number;
    caddyHttps: number;
    /** Caddy's admin API (reload, stop). */
    caddyAdmin: number;
    frankenphpHttp: number;
    frankenphpHttps: number;
    frankenphpAdmin: number;
    /** Where PHP's dump() sends dumps for Logs. */
    dumps: number;
    /** LampRabit's own MCP server over HTTP. */
    mcp: number;
    /** Every service's ports, as "<service id>.<port name>" ("mailpit.ui"); the catalog has their labels and defaults. */
    services: Record<string, number>;
  };
  versions: Partial<Record<Runtime, string | null>>;
  /** The web servers that run; the first is the primary one (main ports, localhost, tools). */
  webServers: Server[];
  phpWorkers: number;
  httpsByDefault: boolean;
  manageHosts: boolean;
  routeMail: boolean;
  checkUpdates: boolean;
  closeToTray: boolean;
  addToPath: boolean;
  startServicesOnLaunch: boolean;
  editor: string;
  /** `worker`: FrankenPHP worker mode (the app stays in memory between requests). */
  sites: Record<string, { ssl: boolean | null; php: string | null; server: Server | null; worker?: boolean; main?: DomainTarget | null; domains?: ExtraDomain[]; keepHost?: boolean | null; processes?: ProjectProcess[]; phpIni?: Record<string, string>; xdebug?: boolean }>;
  profiles: StackProfile[];
  /** What `mysql`, new projects and the database tools use first. */
  defaultDatabase: Database;
  /** The app each database opens in, by service id; absent means KarotX (or the first installed). */
  dbClients?: Record<string, string>;
  /** Object storage folders by service id (RustFS, MinIO); data/<id> when absent. */
  storage: Record<string, string>;
  /** Values of the options services declare in their manifest, by service then option (only those changed from the default). */
  serviceOptions: Record<string, Record<string, string>>;
  /** Services (by id) started again when they crash, a few times in a row at most. */
  autoRestart: string[];
  /** dump() and dd() go to Logs instead of the page. */
  catchDumps: boolean;
  /** The user's domain on Cloudflare for sharing at <project>.<domain>; empty when unset. */
  cloudflareDomain?: string;
  /** Saved ngrok tokens (names only) and the default's id: managed through their own commands. */
  ngrokTokens?: { id: string; label: string; last4: string }[];
  ngrokDefault?: string | null;
  /** LampRabit runs its MCP server over HTTP (ports.mcp). */
  mcpServer: boolean;
  /** Log files over logMaxMb are rotated, logKeep old copies kept, the folder under logTotalMb. */
  logMaxMb: number;
  logKeep: number;
  logTotalMb: number;
  /** What Home greets the user with; empty until the setup guide asks. */
  developerName: string;
}

/** Another local environment (imports.rs): Laragon, XAMPP, Herd… or a folder the user picked. */
export interface ImportSource {
  id: string;
  name: string;
  folders: string[];
  projects: ForeignProject[];
  /** Databases in its own MySQL/MariaDB; they stay there. */
  databases: string[];
}

export interface ForeignProject {
  name: string;
  path: string;
  framework: string | null;
  database: string | null;
  /** A free www/ name for it. */
  target: string;
}

export interface ImportedProject {
  name: string;
  files: number;
  /** Not copied: dependency folders (reinstalled from lock files) and links. */
  skipped: string[];
}

/** One node of a caught dump's value, as dumps.rs renders VarDumper's Data. */
export interface DumpNode {
  kind: "string" | "int" | "float" | "bool" | "null" | "array" | "object" | "resource" | "enum" | "more";
  class?: string;
  value?: string;
  count?: number;
  cut?: number;
  children?: { key: string; node: DumpNode }[];
}

/** A dump() caught from a project. */
export interface Dump {
  id: number;
  time: string;
  project: string | null;
  file: string | null;
  line: number | null;
  /** "GET /users", or the console command. */
  origin: string | null;
  tree: DumpNode;
}

export type Database = "mariadb" | "mysql";

/** A named set of services started and stopped together. */
/** A project's lamprabit.toml: its setup, to commit and share. Subdomains go by their first label. */
export interface ProjectFile {
  php?: string;
  server?: Server;
  ssl?: boolean;
  phpIni?: Record<string, string>;
  main?: DomainTarget;
  domains?: { name: string; target: DomainTarget }[];
  processes?: ProjectProcess[];
}

export interface StackProfile {
  /** Project processes it starts too, as "project/process". */
  processes?: string[];
  name: string;
  services: ServiceKind[];
}

/** CPU (like `top`: 100 is one full core) and memory (bytes) of one service, or "php". */
export interface Usage {
  id: ServiceKind | "php";
  cpu: number;
  memory: number;
  processes: number;
}

/** Removing LampRabit: folders deleted and kept (Settings → Troubleshooting). */
export interface UninstallPlan {
  remove: string[];
  keep: string[];
}

export interface UninstallReport {
  kept: string[];
  /** What couldn't be undone, each saying what to do. */
  problems: string[];
}

export interface EnvPaths {
  root: string;
  www: string;
  logs: string;
  settingsFile: string;
  os: "windows" | "macos" | "linux";
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  takeStartupWarnings: () => invoke<string[]>("take_startup_warnings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  envPaths: () => invoke<EnvPaths>("env_paths"),
  listServices: () => invoke<ServiceInfo[]>("list_services"),
  startService: (kind: ServiceKind) => invoke<void>("start_service", { kind }),
  stopService: (kind: ServiceKind) => invoke<void>("stop_service", { kind }),
  restartService: (kind: ServiceKind) => invoke<void>("restart_service", { kind }),
  serviceOptions: (kind: ServiceKind) => invoke<ServiceOption[]>("service_options", { kind }),
  setServiceOption: (kind: ServiceKind, name: string, value: string) => invoke<ServiceOption[]>("set_service_option", { kind, name, value }),
  inspectServiceFile: (path: string) => invoke<ServiceFile>("inspect_service_file", { path }),
  serviceConfigFiles: (kind: ServiceKind) => invoke<ConfigFileInfo[]>("service_config_files", { kind }),
  /** Every config file: services', php.ini per PHP version, Composer's, settings.toml, hosts. */
  allConfigFiles: () => invoke<(ConfigFileInfo & { owner: string })[]>("all_config_files"),
  /** The backend refuses without `approve`: the user must have seen the review. */
  addServiceFile: (path: string, approve: boolean) => invoke<string>("add_service_file", { path, approve }),
  removeLocalService: (id: string) => invoke<void>("remove_local_service", { id }),
  listSites: () => invoke<SitesInfo>("list_sites"),
  applySites: () => invoke<void>("apply_sites"),
  setSiteSsl: (name: string, ssl: boolean) => invoke<void>("set_site_ssl", { name, ssl }),
  setSitePhp: (name: string, version: string | null) => invoke<void>("set_site_php", { name, version }),
  setLanguageVersion: (name: string, version: string | null) => invoke<void>("set_language_version", { name, version }),
  setSiteServer: (name: string, server: Server | null) => invoke<void>("set_site_server", { name, server }),
  setSiteWorker: (name: string, enabled: boolean) => invoke<void>("set_site_worker", { name, enabled }),
  restartFrankenphpWorkers: () => invoke<void>("restart_frankenphp_workers"),
  phpStatus: () => invoke<PoolStatus[]>("php_status"),
  createProject: (request: NewProject) => invoke<{ url: string; note: string | null }>("create_project", { request }),
  listTemplates: () => invoke<TemplateCatalog>("list_templates"),
  appInfo: (name: string) => invoke<AppInfo>("app_info", { name }),
  appSave: (name: string, config: NodeApp) => invoke<void>("app_save", { name, config }),
  appStart: (name: string) => invoke<AppStatus>("app_start", { name }),
  appStop: (name: string) => invoke<void>("app_stop", { name }),
  appRestart: (name: string) => invoke<AppStatus>("app_restart", { name }),
  appInstall: (name: string) => invoke<void>("app_install", { name }),
  appStatuses: () => invoke<AppStatus[]>("app_statuses"),
  appLogs: (name: string) => invoke<string[]>("app_logs", { name }),
  appFreePort: () => invoke<number>("app_free_port"),
  setSiteDomains: (name: string, domains: ExtraDomain[]) => invoke<void>("set_site_domains", { name, domains }),
  /** Send the app the domain asked for (true), its own address (false), or the default for its language (null). */
  setSiteKeepHost: (name: string, keep: boolean | null) => invoke<void>("set_site_keep_host", { name, keep }),
  /** Where the main domain goes; null follows what's running. */
  setSiteMain: (name: string, target: DomainTarget | null) => invoke<void>("set_site_main", { name, target }),
  /** The project's folders ("public", "admin/public"), for folder pickers. */
  projectFolders: (name: string) => invoke<string[]>("project_folders", { name }),
  setSiteProcesses: (name: string, processes: ProjectProcess[]) => invoke<void>("set_site_processes", { name, processes }),
  /** Statuses and output use the key "project/process" (`processKey`). */
  processStart: (name: string, process: string) => invoke<AppStatus>("process_start", { name, process }),
  processStop: (name: string, process: string) => invoke<void>("process_stop", { name, process }),
  processRestart: (name: string, process: string) => invoke<AppStatus>("process_restart", { name, process }),
  processesAll: (name: string, start: boolean) => invoke<void>("processes_all", { name, start }),
  projectCommands: (name: string) => invoke<ProjectCommands>("project_commands", { name }),
  projectFacts: (name: string) => invoke<ProjectFacts>("project_facts", { name }),
  databaseStatus: (name: string) => invoke<DbStatus | null>("database_status", { name }),
  switchProjectDatabase: (name: string, engine: "mariadb" | "mysql") => invoke<void>("switch_project_database", { name, engine }),
  projectDoctor: (name: string) => invoke<DoctorIssue[]>("project_doctor", { name }),
  mcpStatus: () => invoke<McpStatus>("mcp_status"),
  setMcpServer: (enabled: boolean) => invoke<void>("set_mcp_server", { enabled }),
  /** The app a database opens in; null goes back to KarotX. Applies at once. */
  setDbClient: (database: string, tool: string | null) => invoke<void>("set_db_client", { database, tool }),
  mcpConnect: (client: string, on: boolean) => invoke<string>("mcp_connect", { client, on }),
  doctorFix: (name: string, id: string) => invoke<string>("doctor_fix", { name, id }),
  gitVersion: () => invoke<string | null>("git_version"),
  gitStatus: (name: string) => invoke<GitStatus>("git_status", { name }),
  gitDiff: (name: string, path: string, staged: boolean, untracked: boolean) => invoke<string>("git_diff", { name, path, staged, untracked }),
  gitStage: (name: string, paths: string[], stage: boolean) => invoke<void>("git_stage", { name, paths, stage }),
  gitDiscard: (name: string, paths: string[]) => invoke<void>("git_discard", { name, paths }),
  gitCommit: (name: string, message: string, amend: boolean, all = false) => invoke<string>("git_commit", { name, message, amend, all }),
  gitBranches: (name: string) => invoke<GitBranch[]>("git_branches", { name }),
  gitBranch: (name: string, action: GitBranchAction) => invoke<string>("git_branch", { name, action }),
  gitAbort: (name: string) => invoke<void>("git_abort", { name }),
  gitContinue: (name: string) => invoke<string>("git_continue", { name }),
  gitLog: (name: string, skip: number, limit: number, path?: string) => invoke<GitCommit[]>("git_log", { name, skip, limit, path: path ?? null }),
  gitCommitDetails: (name: string, hash: string) => invoke<GitCommitDetails>("git_commit_details", { name, hash }),
  gitCommitFileDiff: (name: string, hash: string, path: string) => invoke<string>("git_commit_file_diff", { name, hash, path }),
  gitRepoSettings: (name: string) => invoke<GitRepoSettings>("git_repo_settings", { name }),
  gitSetRepoSettings: (name: string, settings: GitRepoSettings) => invoke<void>("git_set_repo_settings", { name, settings }),
  gitSync: (name: string, action: "fetch" | "pull" | "push", op?: string) => invoke<string>("git_sync", { name, action, op: op ?? null }),
  gitCancel: (op: string) => invoke<boolean>("git_cancel", { op }),
  /** Pull a remote's branch into the current one, or push the current one to a named remote branch. */
  gitSyncBranch: (name: string, pull: boolean, remote: string, branch: string, op?: string) => invoke<string>("git_sync_branch", { name, pull, remote, branch, op: op ?? null }),
  gitRemoteTags: (name: string, remote: string) => invoke<string[]>("git_remote_tags", { name, remote }),
  gitStashes: (name: string) => invoke<GitStash[]>("git_stashes", { name }),
  gitStash: (name: string, action: GitStashAction) => invoke<string>("git_stash", { name, action }),
  gitStashFiles: (name: string, index: number) => invoke<GitStashFile[]>("git_stash_files", { name, index }),
  gitStashFileDiff: (name: string, index: number, path: string, untracked: boolean) => invoke<string>("git_stash_file_diff", { name, index, path, untracked }),
  gitStageHunk: (name: string, path: string, hunk: number, unstage: boolean) => invoke<void>("git_stage_hunk", { name, path, hunk, unstage }),
  gitResolve: (name: string, path: string, theirs: boolean) => invoke<void>("git_resolve", { name, path, theirs }),
  gitTags: (name: string) => invoke<GitTag[]>("git_tags", { name }),
  gitTag: (name: string, action: GitTagAction) => invoke<string>("git_tag", { name, action }),
  gitRevert: (name: string, hash: string) => invoke<string>("git_revert", { name, hash }),
  gitRestoreFile: (name: string, hash: string, path: string) => invoke<void>("git_restore_file", { name, hash, path }),
  gitRemote: (name: string, action: GitRemoteAction) => invoke<void>("git_remote", { name, action }),
  gitSetIdentity: (name: string, user: string, email: string) => invoke<void>("git_set_identity", { name, user, email }),
  gitInit: (name: string) => invoke<void>("git_init", { name }),
  gitClone: (url: string, folder?: string, op?: string) => invoke<string>("git_clone", { url, folder: folder ?? null, op: op ?? null }),
  createProjectDatabase: (name: string) => invoke<void>("create_project_database", { name }),
  setProjectEnv: (name: string, key: string, value: string) => invoke<void>("set_project_env", { name, key, value }),
  portsListening: (ports: number[]) => invoke<number[]>("ports_listening", { ports }),
  setSitePhpIni: (name: string, values: Record<string, string>, xdebug: boolean) => invoke<void>("set_site_php_ini", { name, values, xdebug }),
  renameProject: (name: string, newName: string) => invoke<void>("rename_project", { name, newName }),
  deleteProject: (name: string, dropDatabase: boolean) => invoke<void>("delete_project", { name, dropDatabase }),
  setSiteRoute: (name: string, port: number | null) => invoke<void>("set_site_route", { name, port }),
  runProjectCommand: (name: string, label: string, command: string) => invoke<void>("run_project_command", { name, label, command }),
  projectDependencies: (name: string) => invoke<DependencyEcosystem[]>("project_dependencies", { name }),
  dependenciesOutdated: (name: string, manager: DependencyManager) => invoke<OutdatedPackage[]>("dependencies_outdated", { name, manager }),
  dependencyPlan: (name: string, request: DependencyRequest) => invoke<DependencyPlan>("dependency_plan", { name, request }),
  runDependencyAction: (name: string, request: DependencyRequest) => invoke<void>("run_dependency_action", { name, request }),
  stopProjectCommand: (name: string) => invoke<void>("stop_project_command", { name }),
  commandHistory: (name: string) => invoke<CommandRun[]>("command_history", { name }),
  /** Unix ms of each scheduled process's next run, by process name. */
  processNextRuns: (name: string) => invoke<Record<string, number>>("process_next_runs", { name }),
  saveProjectCommands: (name: string, commands: UserCommand[]) => invoke<void>("save_project_commands", { name, commands }),
  openTemplatesFolder: () => invoke<void>("open_templates_folder"),
  /** A template that recreates the project, as YAML. */
  templateFromProject: (name: string) => invoke<string>("template_from_project", { name }),
  /** Checks and saves a template; returns its id. */
  saveTemplate: (yaml: string, replace: boolean) => invoke<string>("save_template", { yaml, replace }),
  /** `ngrokToken`: a saved token's id; null uses the default one. */
  tunnelStart: (provider: TunnelProvider, site: string | null, port: number | null, ngrokToken: string | null = null) =>
    invoke<Tunnel>("tunnel_start", { provider, site, port, ngrokToken }),
  tunnelStop: (id: string) => invoke<void>("tunnel_stop", { id }),
  tunnelList: () => invoke<Tunnel[]>("tunnel_list"),
  /** Saved ngrok authtokens (names only; the tokens stay in the system keychain). */
  ngrokTokens: () => invoke<NgrokToken[]>("ngrok_tokens"),
  /** Fails when Ngrok isn't installed, the name is taken, or it doesn't look like a token. */
  addNgrokToken: (label: string, token: string) => invoke<void>("add_ngrok_token", { label, token }),
  removeNgrokToken: (id: string) => invoke<void>("remove_ngrok_token", { id }),
  setDefaultNgrokToken: (id: string) => invoke<void>("set_default_ngrok_token", { id }),
  cloudflareConnected: () => invoke<boolean>("cloudflare_connected"),
  /** Opens the browser to sign in to Cloudflare; resolves once that's finished. */
  cloudflareLogin: () => invoke<void>("cloudflare_login"),
  nodeStatus: () => invoke<NodeStatus>("node_status"),
  nodeAvailable: () => invoke<NodeRelease[]>("node_available"),
  nodeInstall: (version: string) => invoke<void>("node_install", { version }),
  nodeUse: (version: string) => invoke<void>("node_use", { version }),
  nodeUninstall: (version: string) => invoke<void>("node_uninstall", { version }),
  nodeEnablePackageManagers: () => invoke<void>("node_enable_package_managers"),
  nvmInstall: () => invoke<void>("nvm_install"),
  runtimeUpdates: () => invoke<UpdateNotice[]>("runtime_updates"),
  phpExtensions: (version: string) => invoke<ExtInfo[]>("php_extensions", { version }),
  setPhpExtension: (version: string, name: string, enabled: boolean) =>
    invoke<void>("set_php_extension", { version, name, enabled }),
  installPhpExtension: (version: string, name: string) => invoke<void>("install_php_extension", { version, name }),
  openTerminal: (dir: string | null) => invoke<void>("open_terminal", { dir }),
  openInEditor: (dir: string) => invoke<void>("open_in_editor", { dir }),
  vcRuntimeStatus: () => invoke<{ applicable: boolean; installed: boolean; version: string | null }>("vc_runtime_status"),
  vcRuntimeInstall: () => invoke<void>("vc_runtime_install"),
  /** Resolves to a note when browsers couldn't be covered (Linux without certutil). */
  trustCa: () => invoke<string | null>("trust_ca"),
  listDatabases: (engine: DbEngine) => invoke<string[]>("list_databases", { engine }),
  pgExtensions: (database: string) => invoke<PgExtension[]>("pg_extensions", { database }),
  setPgExtension: (database: string, name: string, action: "enable" | "disable" | "update") => invoke<void>("set_pg_extension", { database, name, action }),
  listBackups: () => invoke<Backup[]>("list_backups"),
  backupDatabase: (engine: DbEngine, database: string) => invoke<Backup>("backup_database", { engine, database }),
  restoreBackup: (engine: DbEngine, path: string, database: string) => invoke<void>("restore_backup", { engine, path, database }),
  deleteBackup: (path: string) => invoke<void>("delete_backup", { path }),
  openCompass: () => invoke<void>("open_compass"),
  ollamaElsewhere: () => invoke<string | null>("ollama_elsewhere"),
  /** True on the first run, until the LampRabit folder's place is confirmed. */
  firstRun: () => invoke<boolean>("first_run"),
  finishFirstRun: () => invoke<void>("finish_first_run"),
  importSources: () => invoke<ImportSource[]>("import_sources"),
  importFolder: (path: string) => invoke<ImportSource>("import_folder", { path }),
  importProject: (source: string, name: string) => invoke<ImportedProject>("import_project", { source, name }),
  checkMoveTarget: (target: string) => invoke<MoveCheck>("check_move_target", { target }),
  environmentInUse: () => invoke<Holder[]>("environment_in_use"),
  stopEnvironmentHolder: (pid: number) => invoke<void>("stop_environment_holder", { pid }),
  moveEnvironment: (target: string) => invoke<Settings>("move_environment", { target }),
  openDbClient: (database?: Database) => invoke<void>("open_db_client", { database: database ?? null }),
  startAll: () => invoke<string[]>("start_all"),
  /** Stops `stop`, then starts `start`; resolves to one message per failed start. */
  applyServices: (start: ServiceKind[], stop: ServiceKind[]) => invoke<string[]>("apply_services", { start, stop }),
  serviceUsage: () => invoke<Usage[]>("service_usage"),
  stopAll: () => invoke<void>("stop_all"),
  prepareForUpdate: () => invoke<void>("prepare_for_update"),
  uninstallPlan: () => invoke<UninstallPlan>("uninstall_plan"),
  uninstall: () => invoke<UninstallReport>("uninstall"),
  checkPort: (port: number) => invoke<boolean>("check_port", { port }),
  portStatus: () => invoke<PortStatus[]>("port_status"),
  stopProcess: (pid: number) => invoke<void>("stop_process", { pid }),
  /** Stops another stack's Windows service and sets it to start by hand (UAC prompt). */
  stopWindowsService: (name: string) => invoke<void>("stop_windows_service", { name }),
  /** Commands another install answers before LampRabit's (system PATH, Windows). */
  pathShadows: () => invoke<{ command: string; path: string }[]>("path_shadows"),
  /** LampRabit's commands first in the system PATH (UAC prompt). */
  putCommandsFirst: () => invoke<void>("put_commands_first"),
  /** NVM's Node first in the system PATH, ahead of another Node.js install (UAC prompt). */
  putNodeFirst: () => invoke<void>("put_node_first"),
  /** Starts the web server for a .test address before it opens, if needed. */
  /** Starts what a .test address needs; returns the services it started. */
  prepareUrl: (url: string) => invoke<string[]>("prepare_url", { url }),
  /** The LampRabit folder and Composer's cache out of Windows Security scans (UAC prompt). */
  excludeFromDefender: () => invoke<void>("exclude_from_defender"),
  clearProblem: (kind: ServiceKind) => invoke<void>("clear_problem", { kind }),
  diagnostics: (redact: boolean) => invoke<string>("diagnostics", { redact }),
  saveText: (path: string, contents: string) => invoke<void>("save_text", { path, contents }),
  readText: (path: string) => invoke<string>("read_text", { path }),
  starterPlan: (runtimes: string[]) => invoke<StarterItem[]>("starter_plan", { runtimes }),
  logHistory: () => invoke<LogHistory>("log_history"),
  /** One source ("apache", "dumps", "project:shop"), or every log with none. */
  clearLogs: (source?: string) => invoke<void>("clear_logs", { source: source ?? null }),
  listDumps: () => invoke<Dump[]>("list_dumps"),
  setCatchDumps: (enabled: boolean) => invoke<void>("set_catch_dumps", { enabled }),
  runtimeInfo: () => invoke<RuntimeCatalog>("runtime_info"),
  /** What `version` (default: the active one, else the newest download) needs. */
  projectFile: (name: string) => invoke<{ file: ProjectFile; matches: boolean } | null>("project_file", { name }),
  saveProjectFile: (name: string) => invoke<void>("save_project_file", { name }),
  applyProcesses: (start: string[], stop: string[]) => invoke<string[]>("apply_processes", { start, stop }),
  projectServiceOffers: (name: string) => invoke<ServiceOffer[]>("project_service_offers", { name }),
  templateServiceOffers: (template: string, name: string) => invoke<ServiceOffer[]>("template_service_offers", { template, name }),
  /** Starts the service, makes the project's bucket, writes its .env lines; returns them. */
  bindProjectService: (name: string, service: Runtime) => invoke<string[]>("bind_project_service", { name, service }),
  /** Puts the lines connecting wrote back; returns the ones kept because they changed since. */
  unbindProjectService: (name: string, service: Runtime) => invoke<string[]>("unbind_project_service", { name, service }),
  /** How a new project's needs get met: [runtime id or "node", oldest version]. */
  projectRequirements: (needs: [string, string | null][]) => invoke<Requirement[]>("project_requirements", { needs }),
  runtimeRequirements: (runtime: Runtime, version?: string) => invoke<Requirement[]>("runtime_requirements", { runtime, version: version ?? null }),
  runtimeCatalog: (runtime: Runtime, fresh = false) => invoke<Release[]>("runtime_catalog", { runtime, fresh }),
  installedRuntimes: () => invoke<InstalledRuntime[]>("installed_runtimes"),
  installRuntime: (release: Release) => invoke<void>("install_runtime", { release }),
  removeRuntime: (runtime: Runtime, version: string) => invoke<void>("remove_runtime", { runtime, version }),
  setActiveVersion: (runtime: Runtime, version: string) =>
    invoke<void>("set_active_version", { runtime, version }),
};
