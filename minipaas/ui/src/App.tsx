// Shell: login, data shared by the pages (apps, history, live log), hash routing
import { useCallback, useEffect, useState } from 'react'
import { mergeEvent, parseRoute, runningId, type Ev, type Route } from './progress.ts'
import { Login, type App as AppT, type Deployment } from './ui.tsx'
import Apps from './pages/Apps.tsx'
import Deploy from './pages/Deploy.tsx'
import AppDetail from './pages/AppDetail.tsx'
import DeploymentDetail from './pages/DeploymentDetail.tsx'

export default function App() {
  // null = not known yet (first /apps call decides)
  const [authed, setAuthed] = useState<boolean | null>(null)
  const [apps, setApps] = useState<AppT[]>([])
  const [history, setHistory] = useState<Deployment[]>([])
  const route = useRoute()

  const refresh = useCallback(async () => {
    const [a, d] = await Promise.all([fetch('/apps'), fetch('/deployments')])
    if (a.status === 401 || d.status === 401) return setAuthed(false)
    setApps(await a.json())
    setHistory(await d.json())
    setAuthed(true)
  }, [])

  // oxlint-disable-next-line react/set-state-in-effect -- first load from the API
  useEffect(() => { refresh() }, [refresh])
  const { events, pull } = useLiveLog(authed === true, refresh)

  if (authed === null) return null
  if (!authed) return <Login onDone={refresh} />

  const running = runningId(history, events)
  const logout = async () => {
    await fetch('/logout', { method: 'POST' })
    setAuthed(false)
  }

  return (
    <main className="tt-main">
      <TopBar route={route} running={running} onLogout={logout} />
      {route.page === 'apps' && <Apps apps={apps} history={history} />}
      {route.page === 'deploy' && <Deploy key={route.host + route.image} apps={apps} initialHost={route.host} initialImage={route.image} events={events}
        pull={pull} running={running} onStarted={refresh} />}
      {route.page === 'app' && <AppDetail host={route.host} apps={apps} history={history} onChanged={refresh} />}
      {route.page === 'deployment' && <DeploymentDetail id={route.id} live={events} pull={pull} />}
    </main>
  )
}

function useRoute(): Route {
  const [route, setRoute] = useState(() => parseRoute(location.hash))
  useEffect(() => {
    const on = () => setRoute(parseRoute(location.hash))
    addEventListener('hashchange', on)
    return () => removeEventListener('hashchange', on)
  }, [])
  return route
}

/**
 * Log of the latest Deployment, followed live over SSE, and its live-only pull progress.
 * Also refreshes the shared data every 5 s and when a Deployment ends.
 */
function useLiveLog(authed: boolean, refresh: () => void) {
  const [events, setEvents] = useState<Ev[]>([])
  const [pull, setPull] = useState<string>()
  useEffect(() => {
    if (!authed) return
    // after a reload: the latest Deployment's recorded log, then follow live
    fetch('/deployments').then((r) => r.json()).then(async (rows: Deployment[]) => {
      if (!rows[0]) return
      const log: Ev[] = await (await fetch(`/deployments/${rows[0].id}/events`)).json()
      setEvents((old) => (old[0]?.id === rows[0].id && old.length > log.length ? old : log))
    })
    const es = new EventSource('/events')
    es.onmessage = (m) => {
      const ev: Ev = JSON.parse(m.data)
      if (ev.step === 'progress') return setPull(ev.detail)
      if (ev.step !== 'pulling') setPull(undefined)
      setEvents((old) => mergeEvent(old, ev))
      if (ev.step === 'succeeded' || ev.step === 'failed') refresh()
    }
    const t = setInterval(refresh, 5000)
    return () => { es.close(); clearInterval(t) }
  }, [authed, refresh])
  return { events, pull }
}

function TopBar({ route, running, onLogout }: { route: Route; running?: number; onLogout: () => void }) {
  const tab = (href: string, label: string, on: boolean) =>
    <a href={href} className={`tab ${on ? 'tab--on' : ''}`}>{label}</a>
  return (
    <div className="top">
      <div className="row" style={{ alignItems: 'center', gap: 24 }}>
        <a href="#/" className="brand"><h1 className="tt-h1">minipaas<span style={{ color: 'var(--primary)' }}>.</span></h1></a>
        <nav className="row">
          {tab('#/', 'Ứng dụng', route.page === 'apps' || route.page === 'app')}
          {tab('#/deploy', 'Triển khai', route.page === 'deploy')}
        </nav>
      </div>
      <div className="row" style={{ alignItems: 'center' }}>
        {running !== undefined && route.page !== 'deploy' &&
          <a className="tt-badge tt-badge--info" href={`#/deployments/${running}`}>Đang triển khai #{running}…</a>}
        <button className="tt-btn tt-btn--outline" onClick={onLogout}>Đăng xuất</button>
      </div>
    </div>
  )
}
