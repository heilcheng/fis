import { useLayoutEffect, useRef, useState } from 'react'

/** The size of the slot a demo sits in, so a stage draws at 1:1 and fills it. */
export function useBox<T extends HTMLElement>(fallback: { width: number; height: number }) {
  const ref = useRef<T>(null)
  const [box, setBox] = useState(fallback)
  useLayoutEffect(() => {
    const node = ref.current
    if (!node) return
    const measure = () => {
      const r = node.getBoundingClientRect()
      setBox({ width: Math.max(1, Math.round(r.width)), height: Math.max(1, Math.round(r.height)) })
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(node)
    return () => observer.disconnect()
  }, [])
  return [ref, box] as const
}

export function useWidth<T extends HTMLElement>(fallback: number) {
  const [ref, box] = useBox<T>({ width: fallback, height: 0 })
  return [ref, box.width] as const
}
