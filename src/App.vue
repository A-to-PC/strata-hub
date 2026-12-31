<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref } from 'vue'
import { openUrl } from '@tauri-apps/plugin-opener'
import CamerasView from './CamerasView.vue'
import AddPrinter from './AddPrinter.vue'
import { freeName, hub, refreshUis, startPolling, stateText, uiUrl, type Printer } from './store'

const active = ref<string>('cameras')
const adding = ref(hub.printers.length === 0)
const renaming = ref<string | null>(null)
const renameText = ref('')
const frameKey = reactive<Record<string, number>>({})
const menu = reactive({ open: false, x: 0, y: 0, id: '' })
const dragId = ref<string | null>(null)

const menuPrinter = computed(() => hub.printers.find((p) => p.id === menu.id))

function select(id: string) { active.value = id }

function openMenu(e: MouseEvent, p: Printer) {
  menu.open = true
  menu.id = p.id
  menu.x = Math.min(e.clientX, window.innerWidth - 230)
  menu.y = e.clientY
}
function closeMenu() { menu.open = false }

async function startRename(p: Printer) {
  closeMenu()
  renaming.value = p.id
  renameText.value = p.name
  await nextTick()
  const el = document.getElementById('rename-' + p.id) as HTMLInputElement | null
  el?.focus(); el?.select()
}
function finishRename(p: Printer) {
  const t = renameText.value.trim()
  if (t) p.name = freeName(t, p.id)
  renaming.value = null
}

function choose(p: Printer, kind: string) { p.ui = kind; closeMenu() }
function reload(p: Printer) { frameKey[p.id] = (frameKey[p.id] || 0) + 1; closeMenu() }
async function lookAgain(p: Printer) {
  closeMenu()
  try { await refreshUis(p); reload(p) } catch (e) { alert(`${p.name}: ${e}`) }
}
function browser(p: Printer) { closeMenu(); const u = uiUrl(p); if (u) openUrl(u) }
function move(p: Printer, by: number) {
  const i = hub.printers.indexOf(p)
  const j = i + by
  if (j < 0 || j >= hub.printers.length) return
  hub.printers.splice(i, 1)
  hub.printers.splice(j, 0, p)
  closeMenu()
}
function remove(p: Printer) {
  closeMenu()
  if (!confirm(`Remove ${p.name} from Strata Hub?`)) return
  hub.printers.splice(hub.printers.indexOf(p), 1)
  delete hub.status[p.id]
  if (active.value === p.id) active.value = 'cameras'
}

function onDrop(target: Printer) {
  const from = hub.printers.find((p) => p.id === dragId.value)
  dragId.value = null
  if (!from || from === target) return
  hub.printers.splice(hub.printers.indexOf(from), 1)
  hub.printers.splice(hub.printers.indexOf(target), 0, from)
}

function added(p: Printer) { adding.value = false; active.value = p.id }

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') { closeMenu(); renaming.value = null }
  if (e.ctrlKey && /^[1-9]$/.test(e.key)) {
    const n = Number(e.key)
    if (n === 1) active.value = 'cameras'
    else if (hub.printers[n - 2]) active.value = hub.printers[n - 2].id
  }
}

onMounted(() => {
  startPolling()
  window.addEventListener('keydown', onKey)
  window.addEventListener('click', closeMenu)
  window.addEventListener('blur', closeMenu)
})
onUnmounted(() => {
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('click', closeMenu)
  window.removeEventListener('blur', closeMenu)
})
</script>

<template>
  <div class="app">
    <nav class="tabs">
      <div class="tab cams-tab" :class="{ on: active === 'cameras' }" title="All cameras (Ctrl+1)" @click="select('cameras')">
        <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M4 7h3l1.5-2h7L17 7h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1zm8 3a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z"/></svg>
        Cameras
      </div>
      <div
        v-for="p in hub.printers" :key="p.id"
        class="tab" :class="{ on: active === p.id, dragging: dragId === p.id }"
        draggable="true"
        :title="`${p.host} - right-click for options, double-click to rename`"
        @click="select(p.id)"
        @dblclick="startRename(p)"
        @contextmenu.prevent.stop="openMenu($event, p)"
        @dragstart="dragId = p.id"
        @dragover.prevent
        @drop.prevent="onDrop(p)"
        @dragend="dragId = null"
      >
        <span class="dot" :class="stateText(hub.status[p.id]).cls" :title="stateText(hub.status[p.id]).text" />
        <input
          v-if="renaming === p.id" :id="'rename-' + p.id" v-model="renameText" class="rename"
          @keydown.enter="finishRename(p)" @blur="finishRename(p)" @click.stop
        />
        <span v-else class="name">{{ p.name }}</span>
        <span v-if="hub.status[p.id]?.state === 'printing'" class="pct">{{ Math.round((hub.status[p.id]?.progress || 0) * 100) }}%</span>
      </div>
      <button class="tab add" title="Add a printer" @click="adding = true">+</button>
    </nav>

    <main class="body">
      <CamerasView v-show="active === 'cameras'" :active="active === 'cameras'" />
      <template v-for="p in hub.printers" :key="p.id">
        <div v-show="active === p.id" class="page">
          <iframe v-if="uiUrl(p)" :key="(frameKey[p.id] || 0) + p.ui" :src="uiUrl(p)" allow="autoplay; fullscreen; clipboard-read; clipboard-write" />
          <div v-else class="empty">
            {{ p.name }} has no Mainsail, Fluidd or Strata Dashboard page that answered.
            <button @click="lookAgain(p)">Look again</button>
          </div>
        </div>
      </template>
    </main>

    <div v-if="menu.open && menuPrinter" class="menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @click.stop>
      <div class="menu-title">{{ menuPrinter.name }} <span class="faint mono">{{ menuPrinter.host }}</span></div>
      <button @click="startRename(menuPrinter)">Rename</button>
      <div class="sep" />
      <div class="menu-label">Page to show</div>
      <button v-for="u in menuPrinter.uis" :key="u.kind" @click="choose(menuPrinter, u.kind)">
        <span class="tick">{{ menuPrinter.ui === u.kind ? '&#x2713;' : '' }}</span>{{ u.label }}
      </button>
      <button @click="lookAgain(menuPrinter)">Look for pages again</button>
      <div class="sep" />
      <button @click="reload(menuPrinter)">Reload</button>
      <button @click="browser(menuPrinter)">Open in browser</button>
      <button :disabled="hub.printers.indexOf(menuPrinter) === 0" @click="move(menuPrinter, -1)">Move left</button>
      <button :disabled="hub.printers.indexOf(menuPrinter) === hub.printers.length - 1" @click="move(menuPrinter, 1)">Move right</button>
      <div class="sep" />
      <button class="danger" @click="remove(menuPrinter)">Remove</button>
    </div>

    <AddPrinter v-if="adding" @close="adding = false" @added="added" />
  </div>
</template>

<style>
:root {
  color-scheme: dark;
  font-family: "Segoe UI", system-ui, -apple-system, Roboto, Ubuntu, sans-serif;
  font-size: 14px;
  color: #e6e9ef;
  background: #0f1115;
}
* { box-sizing: border-box; }
html, body, #app { margin: 0; height: 100%; overflow: hidden; }
button {
  font: inherit; color: inherit; background: #262b35; border: 1px solid #343a46;
  border-radius: 6px; padding: 6px 12px; cursor: pointer;
}
button:hover:not(:disabled) { background: #2f3542; }
button:disabled { opacity: .45; cursor: default; }
button.primary { background: #2f6fed; border-color: #2f6fed; }
button.primary:hover:not(:disabled) { background: #3d7bf0; }
input {
  font: inherit; color: inherit; background: #0f1115; border: 1px solid #343a46;
  border-radius: 6px; padding: 6px 10px; outline: none;
}
input:focus { border-color: #2f6fed; }
.faint { color: #8a93a3; }
.mono { font-family: Consolas, "SF Mono", Menlo, monospace; font-size: 12px; }
.chip { font-size: 12px; padding: 1px 7px; border-radius: 10px; background: #2a2f3a; }
.chip.ok, .dot.ok { background: #2e9d5b; }
.chip.busy, .dot.busy { background: #2f6fed; }
.chip.warn, .dot.warn { background: #c98a1b; }
.chip.bad, .dot.bad { background: #d04545; }
.chip.off, .dot.off { background: #555c69; }
</style>

<style scoped>
.app {
  display: flex; flex-direction: column; height: 100%; box-sizing: border-box;
  /* Android tablets/phones draw the app under the status and navigation bars; desktop insets are 0 */
  padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
}
.tabs {
  display: flex; align-items: stretch; gap: 2px; padding: 6px 6px 0; background: #0b0d10;
  border-bottom: 1px solid #232833; overflow-x: auto; flex: none; user-select: none;
}
.tab {
  display: flex; align-items: center; gap: 8px; padding: 7px 14px; border-radius: 8px 8px 0 0;
  background: #161920; color: #aeb5c2; cursor: pointer; white-space: nowrap; border: 1px solid transparent;
  border-bottom: none; max-width: 240px;
}
.tab:hover { background: #1c2029; color: #e6e9ef; }
.tab.on { background: #1e222b; color: #fff; border-color: #2a2f3a; }
.tab.dragging { opacity: .5; }
.tab .name { overflow: hidden; text-overflow: ellipsis; }
.tab.add { padding: 4px 14px; font-size: 18px; line-height: 1; background: transparent; }
.dot { width: 9px; height: 9px; border-radius: 50%; flex: none; }
.pct { font-size: 12px; color: #8fb3ff; }
.rename { width: 150px; padding: 2px 6px; }
.body { position: relative; flex: 1; min-height: 0; }
.body > * { position: absolute; inset: 0; }
.page iframe { width: 100%; height: 100%; border: 0; background: #fff; }
.empty { height: 100%; display: flex; flex-direction: column; gap: 12px; align-items: center; justify-content: center; color: #8a93a3; }
.menu {
  position: fixed; z-index: 30; min-width: 220px; background: #1b1f27; border: 1px solid #2f3542;
  border-radius: 8px; padding: 6px; box-shadow: 0 10px 30px rgba(0, 0, 0, .5); display: flex; flex-direction: column;
}
.menu button { background: transparent; border: none; text-align: left; padding: 6px 10px; border-radius: 5px; }
.menu button:hover:not(:disabled) { background: #2a3040; }
.menu .danger { color: #ff8a80; }
.menu-title { padding: 6px 10px; font-weight: 600; display: flex; gap: 8px; align-items: baseline; }
.menu-label { padding: 4px 10px; font-size: 12px; color: #8a93a3; }
.tick { display: inline-block; width: 18px; }
.sep { height: 1px; background: #2f3542; margin: 4px 0; }
</style>
