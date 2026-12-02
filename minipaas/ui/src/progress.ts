// Pure UI logic (progress card, deploy form), kept out of App.tsx so `npm test` can check it.

// at = server time (ISO 8601) the step started
export type Ev = { id: number; host: string; step: string; detail: string; at: string }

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
    ?? (last && last.step !== 'succeeded' && last.step !== 'failed' ? last.id : undefined)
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
