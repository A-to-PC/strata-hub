import { reactive, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface WebUi { kind: string; label: string; url: string }
export interface Probe { host: string; moonraker: string; name: string; klippy_state: string; uis: WebUi[] }
export interface Printer { id: string; host: string; moonraker: string; name: string; ui: string; uis: WebUi[] }
export interface Status { online: boolean; klippy: string; state: string; progress: number; filename: string }

const KEY = 'strata-hub.printers'

function load(): Printer[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || '[]')
    return Array.isArray(v) ? v : []
  } catch {
    return []
  }
}

export const hub = reactive({
  printers: load() as Printer[],
  status: {} as Record<string, Status>
})

watch(() => hub.printers, (v) => localStorage.setItem(KEY, JSON.stringify(v)), { deep: true })

/** A name not already used by another tab ("K3M", "K3M 2", ...). */
export function freeName(base: string, except?: string): string {
  const used = new Set(hub.printers.filter((p) => p.id !== except).map((p) => p.name))
  if (!used.has(base)) return base
  let n = 2
  while (used.has(`${base} ${n}`)) n++
  return `${base} ${n}`
}

/** Strata Dashboard first, then Mainsail, then Fluidd, then whatever it has. */
export function preferredUi(uis: WebUi[]): string {
  for (const k of ['dashboard', 'mainsail', 'fluidd']) if (uis.some((u) => u.kind === k)) return k
  return uis[0]?.kind || ''
}

export function addPrinter(p: Probe): Printer {
  const printer: Printer = {
    id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
    host: p.host,
    moonraker: p.moonraker,
    name: freeName(p.name || p.host),
    ui: preferredUi(p.uis),
    uis: p.uis
  }
  hub.printers.push(printer)
  return printer
}

export function uiUrl(p: Printer): string {
  return (p.uis.find((u) => u.kind === p.ui) || p.uis[0])?.url || ''
}

/** Where the printer's relative camera URLs (/webcam/...) resolve. */
export function webBase(p: Printer): string {
  const onWeb = p.uis.find((u) => /^http:\/\/[^/:]+\/$/.test(u.url))
  return (onWeb || p.uis[0])?.url || `http://${p.host}/`
}

export async function refreshUis(p: Printer): Promise<void> {
  const probe = await invoke<Probe>('probe_printer', { host: p.host })
  p.moonraker = probe.moonraker
  p.uis = probe.uis
  if (!p.uis.some((u) => u.kind === p.ui)) p.ui = preferredUi(p.uis)
}

async function poll() {
  await Promise.all(
    hub.printers.map(async (p) => {
      try {
        hub.status[p.id] = await invoke<Status>('status', { moonraker: p.moonraker })
      } catch {
        hub.status[p.id] = { online: false, klippy: '', state: '', progress: 0, filename: '' }
      }
    })
  )
}

export function startPolling() {
  poll()
  setInterval(poll, 5000)
}

export function stateText(s?: Status): { text: string; cls: string } {
  if (!s || !s.online) return { text: 'Offline', cls: 'off' }
  if (s.klippy && s.klippy !== 'ready') return { text: s.klippy === 'startup' ? 'Starting' : 'Klipper ' + s.klippy, cls: 'warn' }
  switch (s.state) {
    case 'printing': return { text: `Printing ${Math.round(s.progress * 100)}%`, cls: 'busy' }
    case 'paused': return { text: `Paused ${Math.round(s.progress * 100)}%`, cls: 'warn' }
    case 'complete': return { text: 'Finished', cls: 'ok' }
    case 'error': return { text: 'Error', cls: 'bad' }
    case 'cancelled': return { text: 'Cancelled', cls: 'ok' }
    default: return { text: 'Ready', cls: 'ok' }
  }
}
