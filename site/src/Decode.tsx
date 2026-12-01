import { useEffect, useRef, useState } from 'react'

// What a fingerprinting script read in fis on two sites, from a real run of
// experiments/shell/fingerprint-test.html in Private mode. The values decode
// out of noise when the section comes into view; the ones that differ light
// up, the ones that match are joined across.

const ROWS: { label: string; a: string; b: string }[] = [
  { label: 'Canvas', a: '0b8c66b3', b: '1e890bcf' },
  { label: 'WebGL', a: 'f9a942d3', b: 'fa93b7e1' },
  { label: 'Audio', a: 'b1e6d233', b: 'b1045ced' },
  { label: 'Plugins', a: '2c5bb812', b: '4e32bc7c' },
  { label: 'Processors', a: '8', b: '8' },
  { label: 'Time zone', a: 'UTC', b: 'UTC' },
  { label: 'Language', a: 'en-US', b: 'en-US' },
  { label: 'Screen', a: '1440 × 900', b: '1440 × 900' },
]
const HEX = '0123456789abcdef'

function Scramble({ text, run, delay }: { text: string; run: number; delay: number }) {
  const [shown, setShown] = useState(text)
  useEffect(() => {
    if (!run) return
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return setShown(text)
    let raf = 0
    const start = performance.now() + delay
    const length = 700
    const tick = (now: number) => {
      const t = Math.max(0, Math.min(1, (now - start) / length))
      const fixed = Math.floor(t * text.length)
      let out = ''
      for (let i = 0; i < text.length; i++) out += i < fixed || text[i] === ' ' ? text[i] : HEX[(Math.random() * 16) | 0]
      setShown(out)
      if (t < 1) raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  }, [run, text, delay])
  return <>{shown}</>
}

export function Decode() {
  const [run, setRun] = useState(0)
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const el = ref.current
    if (!el) return
    const io = new IntersectionObserver(([e]) => e.isIntersecting && (setRun((n) => n || 1), io.disconnect()), { threshold: 0.4 })
    io.observe(el)
    return () => io.disconnect()
  }, [])
  return (
    <div ref={ref} className="decode" data-run={run || undefined}>
      {(['a', 'b'] as const).map((side) => (
        <div key={side} className="decode-site">
          <div className="decode-host">{side === 'a' ? 'localhost' : '127.0.0.1'}</div>
          {ROWS.map((r, i) => {
            const differs = r.a !== r.b
            return (
              <div key={r.label} className="decode-row" data-differs={differs || undefined} style={{ transitionDelay: `${900 + i * 90}ms` }}>
                <span>{r.label}</span>
                <code>
                  <Scramble text={side === 'a' ? r.a : r.b} run={run} delay={i * 90 + (side === 'b' ? 120 : 0)} />
                </code>
              </div>
            )
          })}
        </div>
      ))}
      <button className="decode-again" onClick={() => setRun((n) => n + 1)}>
        Read again
      </button>
    </div>
  )
}
