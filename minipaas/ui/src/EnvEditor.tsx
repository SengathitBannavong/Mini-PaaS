// Env vars of the deploy form, one row each (layout after Vercel's env editor).
// Existing vars show their name only: the value lives in Docker and is never sent to the browser.
import { useState, type ClipboardEvent } from 'react'
import { newVar, pasteVars, type EnvVar } from './progress.ts'

type SetVar = (patch: Partial<EnvVar>) => void

export default function EnvEditor({ vars, onChange }: { vars: EnvVar[]; onChange: (v: EnvVar[]) => void }) {
  // values are masked unless this row is toggled to show (secrets on screen, screenshots, screen sharing)
  const [shown, setShown] = useState<Set<number>>(new Set())
  const toggle = (i: number) => setShown((s) => { const n = new Set(s); if (n.has(i)) n.delete(i); else n.add(i); return n })
  const set = (i: number) => (patch: Partial<EnvVar>) => onChange(vars.map((v, j) => (j === i ? { ...v, ...patch } : v)))
  const drop = (i: number) => onChange(vars.filter((_, j) => j !== i))
  const paste = (i: number) => (e: ClipboardEvent) => {
    const next = pasteVars(vars, i, e.clipboardData.getData('text'))
    if (!next) return
    e.preventDefault()
    onChange(next)
  }

  return (
    <div className="env">
      {vars.length === 0 && <div className="env-row env-none tt-small">Chưa có biến nào.</div>}
      {vars.map((v, i) => v.existing && v.mode !== 'edit'
        ? <KeptRow key={v.name} v={v} set={set(i)} />
        : <EditRow key={i} i={i} v={v} set={set(i)} shown={shown.has(i)} onToggle={() => toggle(i)}
          onDrop={() => drop(i)} onPaste={paste(i)} />)}
      <div className="env-row env-foot">
        <span className="tt-small">Mẹo: dán cả file <span className="mono">.env</span> vào ô Tên để thêm nhiều biến một lần.</span>
        <button type="button" className="tt-btn tt-btn--secondary btn-sm" onClick={() => onChange([...vars, newVar()])}>+ Thêm biến</button>
      </div>
    </div>
  )
}

/** A var the App already has, kept or marked for removal */
function KeptRow({ v, set }: { v: EnvVar; set: SetVar }) {
  const removing = v.mode === 'remove'
  return (
    <div className={`env-row env-head ${removing ? 'env-removed' : ''}`}>
      <span className="env-icon" aria-hidden>{'<>'}</span>
      <div className="env-name">
        <span className="mono">{v.name}</span>
        <span className="tt-small">{removing ? 'Sẽ bị xoá ở lần triển khai này' : 'Giữ nguyên giá trị đang chạy'}</span>
      </div>
      <span className="mono env-mask" aria-label="giá trị bị ẩn">••••••••••••</span>
      <div className="row">
        {removing
          ? <button type="button" className="tt-btn tt-btn--outline btn-sm" onClick={() => set({ mode: 'keep' })}>Hoàn tác</button>
          : <>
            <button type="button" className="tt-btn tt-btn--outline btn-sm" onClick={() => set({ mode: 'edit', value: '' })}>Đổi giá trị</button>
            <button type="button" className="tt-btn tt-btn--outline btn-sm" aria-label={`Xoá ${v.name}`} onClick={() => set({ mode: 'remove' })}>Xoá</button>
          </>}
      </div>
    </div>
  )
}

/** A new var, or a new value for an existing one */
function EditRow({ i, v, set, shown, onToggle, onDrop, onPaste }: {
  i: number; v: EnvVar; set: SetVar; shown: boolean; onToggle: () => void; onDrop: () => void; onPaste: (e: ClipboardEvent) => void
}) {
  return (
    <div className="env-row env-edit">
      <div className="tt-field">
        <label className="tt-label" htmlFor={`en${i}`}>Tên</label>
        <input className="tt-input mono" id={`en${i}`} placeholder="DATABASE_URL" autoComplete="off" spellCheck={false}
          value={v.name} readOnly={v.existing} onPaste={onPaste}
          onChange={(e) => set({ name: e.target.value })} />
      </div>
      <div className="tt-field">
        <label className="tt-label" htmlFor={`ev${i}`}>Giá trị{v.existing && <span className="tt-small"> (mới)</span>}</label>
        {/* textarea, not <input type=password>: password managers would offer to save the secret */}
        <textarea className={`tt-input mono ${shown ? '' : 'masked'}`} id={`ev${i}`} rows={1}
          autoComplete="off" spellCheck={false}
          value={v.value} onChange={(e) => set({ value: e.target.value })} />
      </div>
      <button type="button" className="tt-btn tt-btn--outline btn-sm env-x env-eye" aria-pressed={shown}
        aria-label={`${shown ? 'Ẩn' : 'Hiện'} giá trị ${v.name}`} onClick={onToggle}>
        {shown ? 'Ẩn' : 'Hiện'}
      </button>
      <button type="button" className="tt-btn tt-btn--outline btn-sm env-x"
        aria-label={v.existing ? `Huỷ đổi ${v.name}` : 'Bỏ dòng này'} title={v.existing ? 'Huỷ, giữ giá trị cũ' : 'Bỏ dòng này'}
        onClick={() => (v.existing ? set({ mode: 'keep', value: '' }) : onDrop())}>×</button>
    </div>
  )
}
