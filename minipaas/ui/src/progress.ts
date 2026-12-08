// Pure UI logic (progress card, deploy form), kept out of App.tsx so `npm test` can check it.

// at = server time (ISO 8601) the step started
export type Ev = { id: number; host: string; step: string; detail: string; at: string }

/** Vietnamese label of each step */
export const STEP_LABEL: Record<string, string> = {
  pulling: 'Tải image', starting: 'Khởi chạy', waiting_ready: 'Chờ sẵn sàng',
  draining: 'Chuyển tải', succeeded: 'Hoàn tất', failed: 'Thất bại', removed: 'Đã xoá ứng dụng',
}

export const STEPS = ['pulling', 'starting', 'waiting_ready', 'draining', 'succeeded']

/** Add one live SSE event to the log on screen. */
export function mergeEvent(old: Ev[], ev: Ev): Ev[] {
  if (old[0]?.id !== ev.id) return [ev] // a new Deployment replaces the view
  // the same event can come twice: once in the recorded log loaded after a reload, once live
  return old.some((o) => o.at === ev.at && o.step === ev.step) ? old : [...old, ev]
}

/** CSS class of each STEPS cell: done, now, failed or '' (not reached). */
export function stepClasses(events: Ev[]): string[] {
  const last = events.at(-1)
  const failed = last?.step === 'failed'
  // the step that failed = the last step reached before 'failed'
  const at = STEPS.indexOf((failed ? events.at(-2)?.step : last?.step) ?? '')
  return STEPS.map((s, i) =>
    failed && i === at ? 'step--failed'
      : i < at || (i === at && s === 'succeeded') ? 'step--done'
      : i === at ? 'step--now' : '')
}

/** Id of the Deployment still running, if any: the history says so, or the live log is mid-way.
 *  The API runs one at a time (409), so the deploy button is off while this is set. */
export function runningId(history: { id: number; status: string }[], events: Ev[]): number | undefined {
  const last = events.at(-1)
  return history.find((d) => d.status === 'running')?.id
    ?? (last && !isDone(last) ? last.id : undefined)
}

/** Deploy form env box -> {"KEY": "value"}. One KEY=VALUE per line; blank lines and # comments skipped.
 *  The value is everything after the first '=' (it may contain '=' and spaces). */
export function parseEnv(text: string): { env: Record<string, string> } | { error: string } {
  const env: Record<string, string> = {}
  const lines = text.split('\n')
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].replace(/\r$/, '')
    if (!line.trim() || line.trim().startsWith('#')) continue
    const eq = line.indexOf('=')
    const key = eq > 0 ? line.slice(0, eq).trim() : ''
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) {
      return { error: `Biến môi trường, dòng ${i + 1}: cần dạng TÊN=giá trị (tên gồm chữ, số, _)` }
    }
    env[key] = line.slice(eq + 1)
  }
  return { env }
}

/** Pages, from location.hash. Hash routing: the API already owns the paths /apps and /deployments. */
export type Route =
  | { page: 'apps' }
  | { page: 'deploy'; host: string; image: string }
  | { page: 'app'; host: string }
  | { page: 'deployment'; id: number }

export function parseRoute(hash: string): Route {
  const [path, query] = hash.replace(/^#/, '').split('?')
  const parts = path.split('/').filter(Boolean).map(decodeURIComponent)
  if (parts[0] === 'deploy') {
    const q = new URLSearchParams(query)
    return { page: 'deploy', host: q.get('host') ?? '', image: q.get('image') ?? '' }
  }
  if (parts[0] === 'apps' && parts[1]) return { page: 'app', host: parts[1] }
  if (parts[0] === 'deployments' && /^\d+$/.test(parts[1] ?? '')) return { page: 'deployment', id: Number(parts[1]) }
  return { page: 'apps' }
}

/** Link that opens the App in this browser: only *.localhost resolves to this machine by itself.
 *  3000 = the Router's port (main.rs). */
export function appLink(host: string): string | undefined {
  return host === 'localhost' || host.endsWith('.localhost') ? `http://${host}:3000/` : undefined
}

/** How long each step took: from its event to the next one. The last step has no end yet. */
export function stepTimes(events: Ev[]): { step: string; ms?: number }[] {
  return events.map((e, i) => ({
    step: e.step,
    ms: events[i + 1] ? Date.parse(events[i + 1].at) - Date.parse(e.at) : undefined,
  }))
}

// image@sha256:5ef76186c617…  (full digest stays in the tooltip)
export const shortDigest = (s: string) => s.replace(/(sha256:[0-9a-f]{12})[0-9a-f]+/, '$1…')
export const time = (s: string) => new Date(s).toLocaleString('vi-VN')
/** Run time; still running = time so far */
export const duration = (d: { started_at: string; finished_at: string | null }) => {
  const s = ((d.finished_at ? Date.parse(d.finished_at) : Date.now()) - Date.parse(d.started_at)) / 1000
  return `${s.toFixed(1)} s${d.finished_at ? '' : '…'}`
}

/** One row of the env editor. `existing` = the App already has it (value unknown to the UI). */
export type EnvVar = { name: string; value: string; existing: boolean; mode: 'keep' | 'edit' | 'remove' }

/** Env editor rows -> the deploy body's `env`: only what changes. "v" = set, null = remove.
 *  Rows kept as they are send nothing: the server keeps them. Empty new rows are ignored. */
export function envChanges(vars: EnvVar[]): { env?: Record<string, string | null> } | { error: string } {
  const env: Record<string, string | null> = {}
  for (const v of vars) {
    const name = v.name.trim()
    if (v.mode === 'keep' || (!v.existing && !name && !v.value)) continue
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) return { error: `Tên biến không hợp lệ: "${name}" (chữ, số, _; không bắt đầu bằng số)` }
    if (name in env) return { error: `Biến ${name} bị nhập hai lần` }
    env[name] = v.mode === 'remove' ? null : v.value
  }
  return Object.keys(env).length ? { env } : {}
}

export const newVar = (): EnvVar => ({ name: '', value: '', existing: false, mode: 'edit' })

/** Rows for the App's current env names: existing rows follow `keys` (keeping what the user did to them),
 *  new rows stay unless their name now exists. Always ends with something to type into. */
export function syncVars(vars: EnvVar[], keys: string[]): EnvVar[] {
  const existing = keys.map((name) => vars.find((v) => v.existing && v.name === name)
    ?? { name, value: '', existing: true, mode: 'keep' as const })
  const fresh = vars.filter((v) => !v.existing && !keys.includes(v.name.trim()) && (v.name || v.value))
  return [...existing, ...(fresh.length ? fresh : [newVar()])]
}

/** Text pasted into row `i`'s name box. A .env file ("A=1\nB=2") replaces that row with one row per line,
 *  updating rows that already have the name. null = not a .env file: let the browser paste it as usual. */
export function pasteVars(vars: EnvVar[], i: number, text: string): EnvVar[] | null {
  if (!text.includes('=')) return null
  const parsed = parseEnv(text)
  if ('error' in parsed) return null
  let next = vars.filter((_, j) => j !== i)
  for (const [name, value] of Object.entries(parsed.env)) {
    const at = next.findIndex((v) => v.name === name)
    if (at >= 0) next = next.map((v, j) => (j === at ? { ...v, value, mode: 'edit' } : v))
    else next = [...next, { name, value, existing: false, mode: 'edit' }]
  }
  return next
}

/** The Deployment this event belongs to has ended */
/** The log has ended: a deploy finished, or the row is an App deletion (`removed`, never running). */
export const isDone = (ev?: Ev) => ev?.step === 'succeeded' || ev?.step === 'failed' || ev?.step === 'removed'
