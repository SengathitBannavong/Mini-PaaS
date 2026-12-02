// Pure logic of the progress card, kept out of App.tsx so `npm test` can check it.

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
