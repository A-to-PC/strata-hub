<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { hub, stateText, webBase } from './store'

interface Camera {
  name: string; service: string; stream_url: string; snapshot_url: string
  rotation: number; flip_horizontal: boolean; flip_vertical: boolean
}
interface Tile { key: string; printerId: string; printer: string; cam: Camera }

const props = defineProps<{ active: boolean }>()
const tiles = ref<Tile[]>([])
const loading = ref(false)
const focus = ref<string | null>(null)
const tick = ref(0)          // snapshot refresh for "adaptive" cameras
const broken = ref<Record<string, number>>({})
const cycle = ref(false)     // one camera at a time, next every 10 s
let cycleTimer: number | undefined

async function load() {
  loading.value = true
  const lists = await Promise.all(
    hub.printers.map(async (p) => {
      try {
        const cams = await invoke<Camera[]>('cameras', { moonraker: p.moonraker, webBase: webBase(p) })
        return cams.map((c) => ({ key: `${p.id}/${c.name}`, printerId: p.id, printer: p.name, cam: c }))
      } catch {
        return []
      }
    })
  )
  tiles.value = lists.flat()
  loading.value = false
}

const shown = computed(() => (focus.value ? tiles.value.filter((t) => t.key === focus.value) : tiles.value))
const cols = computed(() => Math.max(1, Math.ceil(Math.sqrt(shown.value.length))))
const rows = computed(() => Math.max(1, Math.ceil(shown.value.length / cols.value)))

/** go2rtc's own player page -> its plain MJPEG stream (no player labels). */
function go2rtc(c: Camera): string | null {
  const m = /^(https?:\/\/[^/]+)\/stream\.html\?(?:.*&)?src=([^&]+)/.exec(c.stream_url)
  return m ? `${m[1]}/api/stream.mjpeg?src=${m[2]}` : null
}

function kind(c: Camera): 'mjpeg' | 'snapshot' | 'page' {
  if (go2rtc(c)) return 'mjpeg'
  if (c.service === 'mjpegstreamer' || c.service === 'uv4l-mjpeg' || c.service === 'ipstream') return 'mjpeg'
  if (c.service === 'mjpegstreamer-adaptive') return 'snapshot'
  return 'page'
}

function withT(url: string, t: number) {
  return url + (url.includes('?') ? '&' : '?') + 't=' + t
}

function src(t: Tile) {
  const c = t.cam
  const retry = broken.value[t.key] || 0
  if (kind(c) === 'snapshot') return withT(c.snapshot_url || c.stream_url, tick.value)
  const url = go2rtc(c) || c.stream_url
  return retry ? withT(url, retry) : url
}

function transform(c: Camera) {
  const parts = []
  if (c.rotation) parts.push(`rotate(${c.rotation}deg)`)
  if (c.flip_horizontal) parts.push('scaleX(-1)')
  if (c.flip_vertical) parts.push('scaleY(-1)')
  return parts.join(' ')
}

function nextCamera() {
  if (!tiles.value.length) return
  const i = tiles.value.findIndex((t) => t.key === focus.value)
  focus.value = tiles.value[(i + 1) % tiles.value.length].key
}

function setCycle(on: boolean) {
  cycle.value = on
  clearInterval(cycleTimer)
  if (on) {
    focus.value = tiles.value[0]?.key ?? null
    cycleTimer = window.setInterval(() => { if (props.active) nextCamera() }, 10000)
  } else {
    focus.value = null
  }
}

/** Zoom button / double-click: leaving the one-camera view also stops the cycle. */
function toggleFocus(t: Tile) {
  if (focus.value) { if (cycle.value) setCycle(false); else focus.value = null }
  else focus.value = t.key
}

function failed(t: Tile) {
  // try the stream again in 10 s (printer rebooting, camera starting)
  setTimeout(() => { broken.value[t.key] = Date.now() }, 10000)
}

let listTimer: number | undefined
let snapTimer: number | undefined
onMounted(() => {
  load()
  listTimer = window.setInterval(load, 60000)
  snapTimer = window.setInterval(() => { if (props.active) tick.value = Date.now() }, 1000)
  window.addEventListener('keydown', onKey)
})
onUnmounted(() => {
  clearInterval(listTimer); clearInterval(snapTimer); clearInterval(cycleTimer)
  window.removeEventListener('keydown', onKey)
})
function onKey(e: KeyboardEvent) {
  if (e.key !== 'Escape' || !props.active) return
  if (cycle.value) setCycle(false); else focus.value = null
}

// camera list reloaded while cycling and the shown camera went away: start again at camera 1
watch(tiles, () => {
  if (cycle.value && !tiles.value.some((t) => t.key === focus.value)) focus.value = tiles.value[0]?.key ?? null
})

watch(() => hub.printers.map((p) => p.id + p.moonraker + p.name).join(), load)
</script>

<template>
  <div class="cams">
    <div v-if="!tiles.length" class="empty">
      <template v-if="loading">Looking for cameras...</template>
      <template v-else-if="!hub.printers.length">Add a printer with the + tab and its cameras show up here.</template>
      <template v-else>None of your printers has a camera set up in Moonraker.</template>
    </div>
    <div v-else class="grid" :style="{ gridTemplateColumns: `repeat(${cols}, 1fr)`, gridTemplateRows: `repeat(${rows}, 1fr)` }">
      <div v-for="t in shown" :key="t.key" class="tile" @dblclick="toggleFocus(t)">
        <div class="media">
          <iframe v-if="kind(t.cam) === 'page'" :src="t.cam.stream_url" allow="autoplay; fullscreen" />
          <img v-else :src="src(t)" :style="{ transform: transform(t.cam) }" @error="failed(t)" />
        </div>
        <div class="label">
          <b>{{ hub.printers.find((p) => p.id === t.printerId)?.name || t.printer }}</b>
          <span v-if="t.cam.name && tiles.filter((x) => x.printerId === t.printerId).length > 1" class="faint">{{ t.cam.name }}</span>
          <span class="chip" :class="stateText(hub.status[t.printerId]).cls">{{ stateText(hub.status[t.printerId]).text }}</span>
        </div>
        <button class="zoom" :title="focus ? 'Back to all cameras (Esc)' : 'Just this camera'" @click.stop="toggleFocus(t)">{{ focus ? '&#x2715;' : '&#x26F6;' }}</button>
      </div>
    </div>
    <label v-if="tiles.length" class="cycle" title="Show each camera full size in turn, 10 s each">
      <input type="checkbox" :checked="cycle" @change="setCycle(($event.target as HTMLInputElement).checked)" /> Cycle
    </label>
    <button class="refresh" title="Look for cameras again" @click="load">&#x21bb;</button>
  </div>
</template>

<style scoped>
.cams { position: relative; height: 100%; background: #000; }
.grid { display: grid; gap: 4px; height: 100%; padding: 4px; box-sizing: border-box; }
.tile { position: relative; background: #0b0d10; border-radius: 6px; overflow: hidden; min-height: 0; }
.media { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; }
.media img { max-width: 100%; max-height: 100%; object-fit: contain; }
.media iframe { width: 100%; height: 100%; border: 0; background: #000; }
.label {
  position: absolute; left: 8px; top: 8px; display: flex; gap: 8px; align-items: center;
  background: rgba(0, 0, 0, .55); padding: 4px 8px; border-radius: 6px; font-size: 13px; pointer-events: none;
}
.zoom { position: absolute; right: 8px; top: 8px; opacity: 0; transition: opacity .15s; }
.tile:hover .zoom { opacity: 1; }
.refresh { position: absolute; right: 12px; bottom: 12px; opacity: .6; }
.refresh:hover { opacity: 1; }
.cycle {
  position: absolute; left: 12px; bottom: 12px; display: flex; gap: 6px; align-items: center;
  background: rgba(0, 0, 0, .55); padding: 5px 10px; border-radius: 6px; font-size: 13px;
  opacity: .7; cursor: pointer; user-select: none;
}
.cycle:hover { opacity: 1; }
.empty { height: 100%; display: flex; align-items: center; justify-content: center; color: #8a93a3; }
.faint { color: #9aa3b2; }
</style>
