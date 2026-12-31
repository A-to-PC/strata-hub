<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { addPrinter, hub, type Probe, type Printer } from './store'

const emit = defineEmits<{ close: []; added: [Printer] }>()
const host = ref('')
const busy = ref(false)
const error = ref('')
const scanning = ref(false)
const found = ref<Probe[] | null>(null)

async function add(h: string) {
  error.value = ''
  busy.value = true
  try {
    const probe = await invoke<Probe>('probe_printer', { host: h })
    emit('added', addPrinter(probe))
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function scan() {
  scanning.value = true
  error.value = ''
  try {
    found.value = await invoke<Probe[]>('scan_network')
  } catch (e) {
    error.value = String(e)
  } finally {
    scanning.value = false
  }
}

const already = (p: Probe) => hub.printers.some((x) => x.host === p.host)
</script>

<template>
  <div class="backdrop" @click.self="emit('close')">
    <div class="dialog">
      <h2>Add a printer</h2>
      <p class="faint">Any Klipper printer with Moonraker: Strata, Mainsail or Fluidd.</p>
      <form class="row" @submit.prevent="add(host)">
        <input v-model="host" class="input" placeholder="IP address or name, e.g. 192.168.1.50" autofocus />
        <button class="primary" :disabled="!host.trim() || busy">{{ busy ? 'Connecting...' : 'Add' }}</button>
      </form>
      <div class="row" style="margin-top: 14px">
        <button :disabled="scanning" @click="scan">{{ scanning ? 'Searching the network...' : 'Find printers on my network' }}</button>
      </div>
      <div v-if="found" class="found">
        <div v-if="!found.length" class="faint">No printers answered on this network.</div>
        <div v-for="p in found" :key="p.host" class="item">
          <div class="col">
            <b>{{ p.name }}</b>
            <span class="faint mono">{{ p.host }}</span>
          </div>
          <span class="grow" />
          <span v-if="already(p)" class="faint">Added</span>
          <button v-else :disabled="busy" @click="add(p.host)">Add</button>
        </div>
      </div>
      <div v-if="error" class="error">{{ error }}</div>
      <div class="row end"><button @click="emit('close')">Close</button></div>
    </div>
  </div>
</template>

<style scoped>
.backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, .55); display: flex; align-items: center; justify-content: center; z-index: 20; }
.dialog { background: #171a21; border: 1px solid #2a2f3a; border-radius: 10px; padding: 20px; width: min(520px, 92vw); max-height: 86vh; overflow: auto; }
h2 { margin: 0 0 4px; font-size: 18px; }
.row { display: flex; gap: 8px; align-items: center; }
.row.end { justify-content: flex-end; margin-top: 16px; }
.input { flex: 1; }
.found { margin-top: 12px; display: flex; flex-direction: column; gap: 6px; }
.item { display: flex; align-items: center; gap: 10px; padding: 8px 10px; background: #1e222b; border-radius: 8px; }
.col { display: flex; flex-direction: column; }
.grow { flex: 1; }
.error { margin-top: 12px; color: #ff8a80; }
</style>
