import { useEffect, useRef } from 'react'

// Obsidian's graph view, alive: notes drift and pull on each other through
// their links, and when the new note arrives it flies in, the graph makes
// room, and light runs along its new links. Drawn to a canvas for smooth
// motion; under reduced motion it settles once and holds still.

type N = { id: string; x: number; y: number; vx: number; vy: number; r: number; fresh?: boolean; born?: number }

export type Graph = { base: [string, number][]; links: [string, string][]; fresh: string; freshLinks: string[] }

const BASE: [string, number][] = [
  ['Ship of Theseus', 8], ['Personal identity', 10], ['Heraclitus', 7], ['Derek Parfit', 6], ['John Locke', 6],
  ['Memory', 5], ['Sorites paradox', 5], ['Mereology', 4], ['Change', 5], ['Teletransportation', 4], ['Vagueness', 4],
  ['Stoicism', 4], ['Identity of indiscernibles', 4], ['Plutarch', 4], ['Thomas Hobbes', 4], ['Four-dimensionalism', 4],
]
const LINKS: [string, string][] = [
  ['Ship of Theseus', 'Personal identity'], ['Ship of Theseus', 'Heraclitus'], ['Ship of Theseus', 'Sorites paradox'],
  ['Ship of Theseus', 'Mereology'], ['Ship of Theseus', 'Plutarch'], ['Ship of Theseus', 'Thomas Hobbes'],
  ['Personal identity', 'Derek Parfit'], ['Personal identity', 'John Locke'], ['John Locke', 'Memory'],
  ['Derek Parfit', 'Teletransportation'], ['Heraclitus', 'Change'], ['Change', 'Stoicism'], ['Sorites paradox', 'Vagueness'],
  ['Mereology', 'Identity of indiscernibles'], ['Mereology', 'Four-dimensionalism'], ['Personal identity', 'Four-dimensionalism'],
]
const NEW = 'Ship of Theseus · my note'
const NEW_LINKS = ['Ship of Theseus', 'Personal identity', 'Heraclitus']
const THESEUS: Graph = { base: BASE, links: LINKS, fresh: NEW, freshLinks: NEW_LINKS }

export function LiveGraph({ joined, graph = THESEUS }: { joined: boolean; graph?: Graph }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const state = useRef<{ joined: boolean; joinedAt: number }>({ joined: false, joinedAt: 0 })
  if (joined !== state.current.joined) state.current = { joined, joinedAt: performance.now() }

  useEffect(() => {
    const el = canvas.current
    if (!el) return
    const ctx = el.getContext('2d')!
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    let w = 0
    let h = 0
    const dpr = Math.min(2, window.devicePixelRatio || 1)
    const size = () => {
      w = el.clientWidth
      h = el.clientHeight
      el.width = w * dpr
      el.height = h * dpr
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    }
    size()
    const ro = new ResizeObserver(size)
    ro.observe(el)

    const seed = (i: number) => {
      const a = i * 2.399963
      const r = 40 + 26 * Math.sqrt(i)
      return { x: Math.cos(a) * r, y: Math.sin(a) * r }
    }
    const nodes: N[] = graph.base.map(([id, r], i) => ({ id, r, vx: 0, vy: 0, ...seed(i) }))
    const byId = new Map(nodes.map((n) => [n.id, n]))
    let added = false

    const tick = (dt: number, now: number) => {
      const st = state.current
      if (st.joined && !added) {
        added = true
        const n: N = { id: graph.fresh, r: 9, x: -420, y: 160, vx: 30, vy: -10, fresh: true, born: now }
        nodes.push(n)
        byId.set(graph.fresh, n)
      }
      if (!st.joined && added) {
        added = false
        nodes.splice(nodes.findIndex((n) => n.id === graph.fresh), 1)
        byId.delete(graph.fresh)
      }
      const links = added ? [...graph.links, ...graph.freshLinks.map((b) => [graph.fresh, b] as [string, string])] : graph.links
      // Repulsion between every pair, springs along links, a gentle pull to the middle.
      for (let i = 0; i < nodes.length; i++) {
        const a = nodes[i]
        for (let j = i + 1; j < nodes.length; j++) {
          const b = nodes[j]
          let dx = b.x - a.x
          let dy = b.y - a.y
          const d2 = dx * dx + dy * dy + 0.01
          const f = 3000 / d2
          const d = Math.sqrt(d2)
          dx /= d
          dy /= d
          a.vx -= dx * f
          a.vy -= dy * f
          b.vx += dx * f
          b.vy += dy * f
        }
      }
      for (const [s, t] of links) {
        const a = byId.get(s)!
        const b = byId.get(t)!
        const dx = b.x - a.x
        const dy = b.y - a.y
        const d = Math.hypot(dx, dy) || 1
        const f = (d - 128) * 0.012
        a.vx += (dx / d) * f
        a.vy += (dy / d) * f
        b.vx -= (dx / d) * f
        b.vy -= (dy / d) * f
      }
      const t = now / 1000
      for (const n of nodes) {
        n.vx += -n.x * 0.0016 + Math.sin(t * 0.6 + n.r * 3.1) * 0.012
        n.vy += -n.y * 0.0016 + Math.cos(t * 0.5 + n.r * 1.7) * 0.012
        n.vx *= 0.9
        n.vy *= 0.9
        n.x += n.vx * dt * 60
        n.y += n.vy * dt * 60
      }
    }

    // A camera that keeps every note in view, easing as the graph moves.
    const cam = { x: 0, y: 0, k: 1 }
    const draw = (now: number) => {
      ctx.clearRect(0, 0, w, h)
      let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity
      for (const n of nodes) {
        if (n.fresh && (now - (n.born ?? 0)) < 900) continue
        x0 = Math.min(x0, n.x); y0 = Math.min(y0, n.y); x1 = Math.max(x1, n.x); y1 = Math.max(y1, n.y)
      }
      const pad = 70
      const k = Math.min(1.6, (w - pad * 2) / Math.max(1, x1 - x0), (h - pad * 2) / Math.max(1, y1 - y0))
      cam.k += (k - cam.k) * 0.06
      cam.x += ((x0 + x1) / 2 - cam.x) * 0.06
      cam.y += ((y0 + y1) / 2 - cam.y) * 0.06
      ctx.save()
      ctx.translate(w / 2, h / 2)
      ctx.scale(cam.k, cam.k)
      ctx.translate(-cam.x, -cam.y)
      const cx = 0
      const cy = 0
      const st = state.current
      const since = (now - st.joinedAt) / 1000
      // Links: faint grey, the new ones violet and drawn out from the new note.
      const fresh = byId.get(graph.fresh)
      for (const [s, tt] of graph.links) {
        const a = byId.get(s)!
        const b = byId.get(tt)!
        ctx.strokeStyle = 'rgba(160,160,160,0.28)'
        ctx.lineWidth = 1
        ctx.beginPath()
        ctx.moveTo(cx + a.x, cy + a.y)
        ctx.lineTo(cx + b.x, cy + b.y)
        ctx.stroke()
      }
      if (fresh) {
        graph.freshLinks.forEach((id, i) => {
          const b = byId.get(id)!
          const p = Math.max(0, Math.min(1, (since - 0.6 - i * 0.2) / 0.7))
          const x1 = cx + fresh.x
          const y1 = cy + fresh.y
          const x2 = x1 + (cx + b.x - x1) * p
          const y2 = y1 + (cy + b.y - y1) * p
          const g = ctx.createLinearGradient(x1, y1, x2, y2)
          g.addColorStop(0, 'rgba(168,139,250,0.95)')
          g.addColorStop(1, 'rgba(168,139,250,0.35)')
          ctx.strokeStyle = g
          ctx.lineWidth = 1.6
          ctx.beginPath()
          ctx.moveTo(x1, y1)
          ctx.lineTo(x2, y2)
          ctx.stroke()
          if (p >= 1) {
            // Light running along the new link.
            const q = (since * 0.6 + i * 0.33) % 1
            const px = x1 + (cx + b.x - x1) * q
            const py = y1 + (cy + b.y - y1) * q
            const glow = ctx.createRadialGradient(px, py, 0, px, py, 9)
            glow.addColorStop(0, 'rgba(226,218,253,0.95)')
            glow.addColorStop(1, 'rgba(168,139,250,0)')
            ctx.fillStyle = glow
            ctx.beginPath()
            ctx.arc(px, py, 9, 0, Math.PI * 2)
            ctx.fill()
          }
        })
      }
      // Nodes, then their names.
      for (const n of nodes) {
        const x = cx + n.x
        const y = cy + n.y
        if (n.fresh) {
          const pulse = 1 + 0.25 * Math.sin(since * 3)
          const halo = ctx.createRadialGradient(x, y, 0, x, y, 34 * pulse)
          halo.addColorStop(0, 'rgba(168,139,250,0.55)')
          halo.addColorStop(1, 'rgba(168,139,250,0)')
          ctx.fillStyle = halo
          ctx.beginPath()
          ctx.arc(x, y, 34 * pulse, 0, Math.PI * 2)
          ctx.fill()
          // A ring that spreads once as it lands.
          if (since < 1.6) {
            ctx.strokeStyle = `rgba(168,139,250,${0.7 * (1 - since / 1.6)})`
            ctx.lineWidth = 2
            ctx.beginPath()
            ctx.arc(x, y, 10 + since * 70, 0, Math.PI * 2)
            ctx.stroke()
          }
          ctx.fillStyle = '#a88bfa'
        } else {
          const linked = fresh && graph.freshLinks.includes(n.id) && since > 0.8
          ctx.fillStyle = linked ? '#cfc3fb' : '#8d8d8d'
        }
        ctx.beginPath()
        ctx.arc(x, y, n.r, 0, Math.PI * 2)
        ctx.fill()
        ctx.font = `${n.fresh ? 600 : 500} ${(n.fresh ? 13 : 11.5) / Math.max(0.8, cam.k)}px Geist, system-ui, sans-serif`
        ctx.textAlign = 'center'
        ctx.fillStyle = n.fresh ? '#efeaff' : 'rgba(190,190,190,0.85)'
        ctx.fillText(n.id, x, y + n.r + 15)
      }
      ctx.restore()
    }

    let raf = 0
    let last = performance.now()
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame)
      const dt = Math.min(0.05, (now - last) / 1000)
      last = now
      tick(dt, now)
      draw(now)
    }
    if (reduced) {
      for (let i = 0; i < 400; i++) tick(0.016, i * 16)
      draw(performance.now())
    } else {
      // Settle before the first frame so the graph appears already arranged.
      for (let i = 0; i < 240; i++) tick(0.016, i * 16)
      raf = requestAnimationFrame(frame)
    }
    return () => {
      cancelAnimationFrame(raf)
      ro.disconnect()
    }
  }, [graph])

  return (
    <div className="fr-live-wrap">
      <canvas ref={canvas} className="fr-live" aria-hidden />
    </div>
  )
}
