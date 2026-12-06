// Env vars of the deploy form, one row each (layout after Vercel's env editor).
// Existing vars show their name only: the value lives in Docker and is never sent to the browser.
import { useState, type ClipboardEvent } from 'react'
import { newVar, parseEnv, type EnvVar } from './progress.ts'

export default function EnvEditor({ vars, onChange }: { vars: EnvVar[]; onChange: (v: EnvVar[]) => void }) {
  // values are masked unless this row is toggled to show (secrets on screen, screenshots, screen sharing)
  const [shown, setShown] = useState<Set<number>>(new Set())
  const toggle = (i: number) => setShown((s) => { const n = new Set(s); if (n.has(i)) n.delete(i); else n.add(i); return n })
  const set = (i: number, patch: Partial<EnvVar>) => onChange(vars.map((v, j) => (j === i ? { ...v, ...patch } : v)))
  const drop = (i: number) => onChange(vars.filter((_, j) => j !== i))

  // paste "A=1\nB=2" (a .env file) into a name box -> one row per line
  const paste = (i: number, e: ClipboardEvent) => {
    const text = e.clipboardData.getData('text')
    if (!text.includes('=')) return
    const parsed = parseEnv(text)
    if ('error' in parsed) return
    e.preventDefault()
    let next = vars.filter((_, j) => j !== i)
    for (const [name, value] of Object.entries(parsed.env)) {
      const at = next.findIndex((v) => v.name === name)
      if (at >= 0) next = next.map((v, j) => (j === at ? { ...v, value, mode: 'edit' } : v))
      else next = [...next, { name, value, existing: false, mode: 'edit' }]
    }
    onChange(next)
  }

  return (
    <div className="env">
      {vars.length === 0 && <div className="env-row env-none tt-small">Chưa có biến nào.</div>}
      {vars.map((v, i) => v.existing && v.mode !== 'edit' ? (
        <div key={v.name} className={`env-row env-head ${v.mode === 'remove' ? 'env-removed' : ''}`}>
          <span className="env-icon" aria-hidden>{'<>'}</span>
          <div className="env-name">
            <span className="mono">{v.name}</span>
            <span className="tt-small">{v.mode === 'remove' ? 'Sẽ bị xoá ở lần triển khai này' : 'Giữ nguyên giá trị đang chạy'}</span>
          </div>
          <span className="mono env-mask" aria-label="giá trị bị ẩn">••••••••••••</span>
          <div className="row">
            {v.mode === 'remove'
              ? <button type="button" className="tt-btn tt-btn--outline btn-sm" onClick={() => set(i, { mode: 'keep' })}>Hoàn tác</button>
              : <>
                <button type="button" className="tt-btn tt-btn--outline btn-sm" onClick={() => set(i, { mode: 'edit', value: '' })}>Đổi giá trị</button>
                <button type="button" className="tt-btn tt-btn--outline btn-sm" aria-label={`Xoá ${v.name}`} onClick={() => set(i, { mode: 'remove' })}>Xoá</button>
              </>}
          </div>
        </div>
      ) : (
        <div key={i} className="env-row env-edit">
          <div className="tt-field">
            <label className="tt-label" htmlFor={`en${i}`}>Tên</label>
            <input className="tt-input mono" id={`en${i}`} placeholder="DATABASE_URL" autoComplete="off" spellCheck={false}
              value={v.name} readOnly={v.existing} onPaste={(e) => paste(i, e)}
              onChange={(e) => set(i, { name: e.target.value })} />
          </div>
          <div className="tt-field">
            <label className="tt-label" htmlFor={`ev${i}`}>Giá trị{v.existing && <span className="tt-small"> (mới)</span>}</label>
            {/* textarea, not <input type=password>: password managers would offer to save the secret */}
            <textarea className={`tt-input mono ${shown.has(i) ? '' : 'masked'}`} id={`ev${i}`} rows={1}
              autoComplete="off" spellCheck={false}
              value={v.value} onChange={(e) => set(i, { value: e.target.value })} />
          </div>
          <button type="button" className="tt-btn tt-btn--outline btn-sm env-x env-eye" aria-pressed={shown.has(i)}
            aria-label={`${shown.has(i) ? 'Ẩn' : 'Hiện'} giá trị ${v.name}`} onClick={() => toggle(i)}>
            {shown.has(i) ? 'Ẩn' : 'Hiện'}
          </button>
          <button type="button" className="tt-btn tt-btn--outline btn-sm env-x"
            aria-label={v.existing ? `Huỷ đổi ${v.name}` : 'Bỏ dòng này'} title={v.existing ? 'Huỷ, giữ giá trị cũ' : 'Bỏ dòng này'}
            onClick={() => (v.existing ? set(i, { mode: 'keep', value: '' }) : drop(i))}>×</button>
        </div>
      ))}
      <div className="env-row env-foot">
        <span className="tt-small">Mẹo: dán cả file <span className="mono">.env</span> vào ô Tên để thêm nhiều biến một lần.</span>
        <button type="button" className="tt-btn tt-btn--secondary btn-sm" onClick={() => onChange([...vars, newVar()])}>+ Thêm biến</button>
      </div>
    </div>
  )
}
