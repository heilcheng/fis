import { useEffect, useRef, useState } from 'react'
import bench from './bench.json'
import { Mark } from './Race'

// How each browser is put together: the engine that draws pages, what its own
// windows and controls are made of, and what that costs on disk. Sizes are the
// ones measured for the benchmark, on a log scale so 5 MB and 2 GB both fit.

type Kind = 'native' | 'chromium' | 'web'
const BUILD: { name: string; engine: string; ui: string; kind: Kind }[] = [
  { name: 'fis', engine: 'WebKit, the copy in macOS', ui: 'AppKit, from Rust', kind: 'native' },
  { name: 'Safari', engine: 'WebKit', ui: 'AppKit', kind: 'native' },
  { name: 'DuckDuckGo', engine: 'WebKit, the copy in macOS', ui: 'AppKit, from Swift', kind: 'native' },
  { name: 'Chrome', engine: 'Blink, bundled', ui: "Chromium's own views", kind: 'chromium' },
  { name: 'Brave', engine: 'Blink, bundled', ui: "Chromium's own views", kind: 'chromium' },
  { name: 'Edge', engine: 'Blink, bundled', ui: "Chromium's own views", kind: 'chromium' },
  { name: 'Opera', engine: 'Blink, bundled', ui: "Chromium's own views", kind: 'chromium' },
  { name: 'Vivaldi', engine: 'Blink, bundled', ui: 'Web pages on Chromium', kind: 'web' },
  { name: 'Firefox', engine: 'Gecko, bundled', ui: 'HTML and JavaScript', kind: 'web' },
  { name: 'LibreWolf', engine: 'Gecko, bundled', ui: 'HTML and JavaScript', kind: 'web' },
  { name: 'Mullvad Browser', engine: 'Gecko, bundled', ui: 'HTML and JavaScript', kind: 'web' },
  { name: 'Tor Browser', engine: 'Gecko, bundled', ui: 'HTML and JavaScript', kind: 'web' },
]

type Row = { browser: string; median: number }
const sizes = new Map(
  ((bench as { metrics: { key: string; rows: Row[] }[] }).metrics.find((m) => m.key === 'size')?.rows ?? []).map((r) => [r.browser, r.median]),
)
const LO = Math.log10(2), HI = Math.log10(4000)
const share = (mb: number) => Math.max(0.02, (Math.log10(mb) - LO) / (HI - LO))
const label = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${mb < 10 ? mb.toFixed(1) : Math.round(mb)} MB`)

export function Build() {
  const ref = useRef<HTMLDivElement>(null)
  const [seen, setSeen] = useState(false)
  useEffect(() => {
    const el = ref.current
    if (!el) return
    const io = new IntersectionObserver(([e]) => e.isIntersecting && (setSeen(true), io.disconnect()), { threshold: 0.25 })
    io.observe(el)
    return () => io.disconnect()
  }, [])
  const rows = BUILD.filter((b) => sizes.has(b.name))
  return (
    <div ref={ref} className="build" data-seen={seen || undefined}>
      <div className="build-head" aria-hidden>
        <span>Browser</span>
        <span>Draws pages with</span>
        <span>Its own windows are</span>
        <span>On disk</span>
      </div>
      {rows.map((b, i) => {
        const mb = sizes.get(b.name)!
        return (
          <div key={b.name} className="build-row" data-kind={b.kind} data-fis={b.name === 'fis' || undefined} style={{ ['--i' as string]: i }}>
            <span className="build-name">
              <Mark name={b.name} /> {b.name}
            </span>
            <span className="build-engine">{b.engine}</span>
            <span className="build-ui">{b.ui}</span>
            <span className="build-size">
              <span className="build-bar" style={{ ['--w' as string]: share(mb) }} />
              <b>{label(mb)}</b>
            </span>
          </div>
        )
      })}
      <p className="build-note">
        The WebKit browsers reuse the engine macOS already ships, which Apple patches with each system update, so their apps stay small. The others bring an engine of their own and update it themselves. Sizes are the app bundles as installed, on a log scale.
      </p>
    </div>
  )
}
