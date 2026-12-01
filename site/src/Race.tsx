import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import bench from './bench.json'

// The benchmark as a race: one row per browser with its own mark, bars that
// grow from zero when the chart comes into view, numbers that count up with
// them, and rows that slide into their new order when another measure is
// picked. Lower is better, so the shortest bar is on top.

type Row = { browser: string; version: string; median: number; min: number; max: number }
type Metric = { key: string; title: string; sub: string; unit: string; digits: number; rows: Row[]; missing?: string }
const metrics = (bench as { metrics: Metric[] }).metrics

// Each browser's own logo: alrra/browser-logos for the big ones, and the
// project's own site for DuckDuckGo, LibreWolf and Mullvad.
const marks: Record<string, { img?: string }> = {
  fis: { img: './icon.png' },
  Safari: { img: './logos/safari.png' },
  Chrome: { img: './logos/chrome.png' },
  Brave: { img: './logos/brave.png' },
  Edge: { img: './logos/edge.png' },
  Firefox: { img: './logos/firefox.png' },
  Opera: { img: './logos/opera.png' },
  Vivaldi: { img: './logos/vivaldi.png' },
  LibreWolf: { img: './logos/librewolf.svg' },
  'Mullvad Browser': { img: './logos/mullvad.png' },
  'Tor Browser': { img: './logos/tor.png' },
  DuckDuckGo: { img: './logos/duckduckgo.png' },
}

const ROW = 50

export function Mark({ name }: { name: string }) {
  const m = marks[name] ?? {}
  if (m.img) return <img className="race-mark" src={m.img} alt="" />
  return <span className="race-mark race-mark--none" aria-hidden />
}

function useCount(target: number, run: boolean, ms = 1100) {
  const [v, setV] = useState(0)
  useEffect(() => {
    if (!run) return
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return setV(target)
    let raf = 0
    const from = performance.now()
    const start = v
    const tick = (now: number) => {
      const t = Math.min(1, (now - from) / ms)
      const e = 1 - Math.pow(1 - t, 4)
      setV(start + (target - start) * e)
      if (t < 1) raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [target, run])
  return v
}

function Value({ value, digits, unit, run, delay }: { value: number; digits: number; unit: string; run: boolean; delay: number }) {
  const [go, setGo] = useState(false)
  useEffect(() => {
    if (!run) return
    const t = window.setTimeout(() => setGo(true), delay)
    return () => clearTimeout(t)
  }, [run, delay])
  const v = useCount(value, go)
  return (
    <span className="race-val">
      {v.toLocaleString('en-US', { minimumFractionDigits: digits, maximumFractionDigits: digits })}
      <i>{unit === '%' ? '%' : ` ${unit}`}</i>
    </span>
  )
}

export function Race() {
  const [index, setIndex] = useState(0)
  const [seen, setSeen] = useState(false)
  const ref = useRef<HTMLDivElement>(null)
  const m = metrics[index]
  const order = [...m.rows].sort((a, b) => a.median - b.median)
  const top = Math.max(...m.rows.map((r) => r.max)) * 1.04
  const all = [...new Set(metrics.flatMap((x) => x.rows.map((r) => r.browser)))]

  useEffect(() => {
    const el = ref.current
    if (!el) return
    const io = new IntersectionObserver(([e]) => e.isIntersecting && (setSeen(true), io.disconnect()), { threshold: 0.35 })
    io.observe(el)
    return () => io.disconnect()
  }, [])

  // The tab indicator slides under the chosen measure.
  const tabs = useRef<HTMLDivElement>(null)
  const [bar, setBar] = useState({ x: 0, w: 0 })
  useLayoutEffect(() => {
    const el = tabs.current?.children[index] as HTMLElement | undefined
    if (el) setBar({ x: el.offsetLeft, w: el.offsetWidth })
  }, [index])

  return (
    <div ref={ref} className="race" data-seen={seen || undefined}>
      <div className="race-head">
        <div className="race-tabs" ref={tabs} role="tablist" aria-label="Measure">
          {metrics.map((x, i) => (
            <button key={x.key} role="tab" aria-selected={i === index} className="race-tab" onClick={() => setIndex(i)}>
              {x.title}
            </button>
          ))}
          <span className="race-ind" style={{ transform: `translateX(${bar.x}px)`, width: bar.w }} />
        </div>
        <p className="race-sub">{m.sub}</p>
      </div>
      <div className="race-rows" style={{ height: order.length * ROW }}>
        {all.map((name) => {
          const r = m.rows.find((x) => x.browser === name)
          const rank = r ? order.indexOf(r) : order.length - 1
          const delay = 120 + rank * 90
          return (
            <div key={name} className="race-row" data-fis={name === 'fis' || undefined} data-missing={!r || undefined} style={{ transform: `translateY(${rank * ROW}px)` }}>
              <span className="race-who">
                <Mark name={name} />
                <span className="race-name">{name}</span>
              </span>
              <span className="race-track">
                <span className="race-fill" style={{ transform: `scaleX(${seen && r ? r.median / top : 0})`, transitionDelay: `${delay}ms` }} />
                {r && r.max > r.min && <span className="race-range" style={{ left: `${(r.min / top) * 100}%`, width: `${((r.max - r.min) / top) * 100}%` }} />}
              </span>
              {r ? <Value value={r.median} digits={m.digits} unit={m.unit} run={seen} delay={delay} /> : <span className="race-val race-val--none">not measured</span>}
            </div>
          )
        })}
      </div>
      {m.missing && <p className="race-foot">{m.missing}</p>}
    </div>
  )
}
