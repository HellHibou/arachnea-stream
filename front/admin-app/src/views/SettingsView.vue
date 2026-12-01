<script setup lang="ts">
import ProfileQuotaSection from '@/components/ProfileQuotaSection.vue'
import ProxySettingsSection from '@/components/ProxySettingsSection.vue'
import type { ProxySettingsUpdate } from '@/services/adminApi'
import { computed, onMounted, ref, type ComputedRef } from 'vue'
import { useRoute } from 'vue-router'

import { useAdminApi } from '@/composables/useAdminApi'
import { isDesktopApp } from '@/services/adminApi'
import { useI18n } from '@/i18n'
import { getAppBasePath } from '@/services/baseUrl'
import type { SettingsResponse, SettingSource } from '@/services/adminApi'

const { t } = useI18n()
const route = useRoute()
const { getStatus, getSettings, updateSettings, setAdminPassword, isLoading, error } = useAdminApi()

/** Route name of the restricted popup variant rendered by the desktop window. */
const POPUP_ROUTE_NAME = 'settings-popup'

/**
 * Wait for the deferred application (1 s) and its bounded connection drain
 * (2 s) before navigating to the newly bound listener.
 */
const REDIRECT_DELAY_MS = 4000

const settings = ref<SettingsResponse | null>(null)
const passwordConfigured = ref(false)
const localError = ref<string | null>(null)
const successMessage = ref<string | null>(null)
const redirectTarget = ref<string | null>(null)

const proxyDraft = ref<ProxySettingsUpdate>({})
const port = ref<number | null>(null)
const networkMode = ref<string>('private')
const entrypointRoot = ref('')

const editableHttpSettings = computed(() => ({
  port: !!settings.value && settings.value.server_port_source !== 'command_line',
  network: !!settings.value && settings.value.network_mode_source !== 'command_line',
  root: !!settings.value && settings.value.entrypoint_root_source !== 'command_line',
}))
const hasEditableHttpSettings = computed(() => Object.values(editableHttpSettings.value).some(Boolean))

const currentCountry = ref('')
const chromeExecutable = ref('')

const editableChromeExecutable = computed(
  () => !!settings.value && settings.value.chrome_executable_source !== 'command_line',
)

/** Display units for the cache size fields, as multiples of one K (kilobyte). */
type CacheUnit = 'K' | 'M' | 'G'

const CACHE_UNIT_FACTORS: Record<CacheUnit, number> = { K: 1, M: 1024, G: 1048576 }

const DEFAULT_CACHE_BLOCK_SIZE_KIB = 16 * 1024

/**
 * Per-field state: the reference value stays in K, the display converts.
 *
 * `stepMode` drives the spinner step: `fourKib` steps the block size by
 * ± 4 K; `oneUnitOrBlock` steps the bounds by one display unit, unless the
 * block size converted in that unit is >= 1, in which case one step adds or
 * subtracts exactly one block size (already a block multiple).
 */
function createCacheField(
  initialKib: number,
  stepMode: 'fourKib' | 'oneUnitOrBlock',
) {
  const kib = ref<number | null>(initialKib)
  const unit = ref<CacheUnit>('K')
  const dirty = ref(false)
  const factor = computed(() => CACHE_UNIT_FACTORS[unit.value])
  const display = computed<number | null>({
    get: () => (kib.value === null ? null : kib.value / factor.value),
    set: (value) => {
      dirty.value = true
      if (value === null || Number.isNaN(value)) {
        kib.value = null
        return
      }
      let raw = value * factor.value
      // Cache sizes are never negative: the spinner and manual input clamp at
      // 0, which clears the override.
      if (raw < 0) {
        raw = 0
      }
      // Snap the disk/memory bounds to the nearest multiple of the block
      // size: the spinner steps by one display unit, then the difference is
      // absorbed (added or subtracted) to land on a block multiple. A bound
      // may be 0 (override cleared) but never strictly between 0 and the
      // block size.
      if (stepMode === 'oneUnitOrBlock') {
        const blockKib = effectiveBlockKib.value
        if (blockKib > 0) {
          raw = Math.round(raw / blockKib) * blockKib
        }
      }
      kib.value = Math.round(raw)
    },
  })
  /** Spinner step expressed in the currently selected display unit. */
  const stepDisplay = computed(() => {
    if (stepMode === 'fourKib') {
      return 4 / factor.value
    }
    const blockKib = effectiveBlockKib.value
    return blockKib / factor.value >= 1 ? blockKib / factor.value : 1
  })
  return { kib, unit, dirty, display, stepDisplay }
}

const cacheMaxDisk = createCacheField(100 * 1024, 'oneUnitOrBlock')
const cacheMaxMemory = createCacheField(32 * 1024, 'oneUnitOrBlock')
// The block size steps by ± 4 K.
const cacheBlockSize = createCacheField(DEFAULT_CACHE_BLOCK_SIZE_KIB, 'fourKib')

const cacheFields = [cacheMaxDisk, cacheMaxMemory, cacheBlockSize] as const

const cacheUnitItems: Array<{ value: CacheUnit; title: string }> = [
  { value: 'K', title: 'K' },
  { value: 'M', title: 'M' },
  { value: 'G', title: 'G' },
]

/** Picks the largest unit that displays the value without a fraction. */
function pickUnit(kib: number): CacheUnit {
  if (kib % CACHE_UNIT_FACTORS.G === 0) return 'G'
  if (kib % CACHE_UNIT_FACTORS.M === 0) return 'M'
  return 'K'
}

function resetCacheFields(settings: SettingsResponse): void {
  cacheMaxDisk.kib.value = settings.cache_max_disk_bytes
  cacheMaxMemory.kib.value = settings.cache_max_memory_bytes
  cacheBlockSize.kib.value = settings.cache_block_size_bytes
  cacheMaxDisk.unit.value = pickUnit(settings.cache_max_disk_bytes)
  cacheMaxMemory.unit.value = pickUnit(settings.cache_max_memory_bytes)
  cacheBlockSize.unit.value = pickUnit(settings.cache_block_size_bytes)
  for (const field of cacheFields) {
    field.dirty.value = false
  }
}

/**
 * Returns the request value of a cache field: the current K value when
 * edited, or `undefined` to leave the setting untouched.
 */
function cacheRequestValue(field: (typeof cacheFields)[number]): number | undefined {
  if (!field.dirty.value) {
    return undefined
  }
  return field.kib.value ?? 0
}

/** Effective K bounds used by the local cross-field validation. */
const effectiveBlockKib: ComputedRef<number> = computed(
  () => cacheBlockSize.kib.value ?? DEFAULT_CACHE_BLOCK_SIZE_KIB,
)
const effectiveDiskKib = computed(() => cacheMaxDisk.kib.value ?? 100 * 1024)
const effectiveMemoryKib = computed(() => cacheMaxMemory.kib.value ?? 32 * 1024)

const currentPassword = ref('')
const newPassword = ref('')
const confirmPassword = ref('')
const passwordError = ref<string | null>(null)
const passwordSuccess = ref<string | null>(null)

/**
 * Restricted popup variant: the full shell stays visible, but the "Server"
 * and "Password" cards are hidden and only the application settings are
 * submitted. Applies to the dedicated desktop administration window (always)
 * and to the legacy `settings-popup` route.
 */
const popupMode = computed(() => isDesktopApp() || route.name === POPUP_ROUTE_NAME)

const isLocalModeAllowed = computed(() => {
  return ['localhost', '127.0.0.1', '::1'].includes(window.location.hostname)
})

const networkModes = computed(() => {
  const modes = [
    { value: 'private', title: t('settings.networkModePrivate') },
    { value: 'public', title: t('settings.networkModePublic') },
  ]

  return isLocalModeAllowed.value
    ? [{ value: 'local', title: t('settings.networkModeLocal') }, ...modes]
    : modes
})

function sourceLabel(source: SettingSource): string {
  switch (source) {
    case 'command_line':
      return t('settings.sourceCommandLine')
    case 'configuration':
      return t('settings.sourceConfiguration')
    default:
      return t('settings.sourceDefault')
  }
}

/**
 * Source hint of a field, or `undefined` when the effective value comes from
 * the runtime default (nothing worth reporting).
 */
function sourceHint(source: SettingSource | undefined): string | undefined {
  return source && source !== 'default'
    ? t('settings.source', { source: sourceLabel(source) })
    : undefined
}

async function loadSettings(): Promise<void> {
  const [statusResult, settingsResult] = await Promise.all([getStatus(), getSettings()])
  if (statusResult) {
    passwordConfigured.value = statusResult.password_configured
  }
  if (settingsResult) {
    settings.value = settingsResult
    if (settingsResult.proxy) {
      proxyDraft.value = { enabled: settingsResult.proxy.enabled, server_port: settingsResult.proxy.server_port ?? undefined, network_mode: settingsResult.proxy.network_mode }
    }
    port.value = settingsResult.server_port
    networkMode.value = settingsResult.network_mode
    entrypointRoot.value = settingsResult.entrypoint_root ?? ''
    currentCountry.value = settingsResult.current_country ?? ''
    chromeExecutable.value = settingsResult.chrome_executable
    resetCacheFields(settingsResult)
  }
}

/**
 * Schedules the navigation to the new administration URL once the running
 * server has re-bound its listener (port or entrypoint root change).
 */
function scheduleRedirect(target: string): void {
  redirectTarget.value = target
  setTimeout(() => {
    window.location.assign(target)
  }, REDIRECT_DELAY_MS)
}

/**
 * Returns whether the target admin URL differs from the one currently serving
 * this page (port or entrypoint root change).
 */
function redirectToAnotherBase(target: string): boolean {
  const normalized = new URL(target)
  normalized.pathname = `${normalized.pathname.replace(/\/+$/, '')}/`
  const current = new URL(window.location.origin + getAppBasePath())
  current.pathname = `${current.pathname.replace(/\/+$/, '')}/`
  return normalized.toString() !== current.toString()
}

const chromeExecutableHint = computed(() => {
  if (!settings.value) {
    return undefined
  }
  const parts: string[] = []
  const source = sourceHint(settings.value.chrome_executable_source)
  if (source) {
    parts.push(source)
  }
  parts.push(
    settings.value.resolved_chrome_executable
      ? t('settings.chromeExecutableResolved', {
          path: settings.value.resolved_chrome_executable,
        })
      : t('settings.chromeExecutableNotFound'),
  )
  parts.push(t('settings.chromeExecutableRestart'))
  return parts.join(' - ')
})

async function handleSaveSettings(): Promise<void> {
  localError.value = null
  successMessage.value = null
  redirectTarget.value = null

  const country = currentCountry.value.trim().toUpperCase()
  if (country && !/^[A-Z]{2}$/.test(country)) {
    localError.value = t('settings.countryInvalid')
    return
  }
  const cacheValues = [cacheMaxDisk.kib.value, cacheMaxMemory.kib.value, cacheBlockSize.kib.value]
  if (cacheValues.some((value) => value !== null && (!Number.isInteger(value) || value < 0))) {
    localError.value = t('settings.cacheInvalid')
    return
  }
  if (effectiveBlockKib.value <= 0 || effectiveBlockKib.value % 4 !== 0) {
    localError.value = t('settings.cacheBlockMultiple')
    return
  }
  if (
    effectiveBlockKib.value >= effectiveDiskKib.value ||
    effectiveBlockKib.value >= effectiveMemoryKib.value
  ) {
    localError.value = t('settings.cacheBlockTooLarge')
    return
  }

  // The popup variant only submits the application settings; the full page
  // submits only server settings that are not pinned by the command line.
  // Cache values are sent in K (kilobytes); an edited-but-empty field sends
  // `0` to clear the override.
  const cacheChanges = {
    cache_max_disk_bytes: cacheRequestValue(cacheMaxDisk),
    cache_max_memory_bytes: cacheRequestValue(cacheMaxMemory),
    cache_block_size_bytes: cacheRequestValue(cacheBlockSize),
  }
  const chromeValue = chromeExecutable.value.trim()
  const chromeChanges = editableChromeExecutable.value
    && chromeValue !== (settings.value?.chrome_executable ?? '').trim()
    ? { chrome_executable: chromeValue }
    : {}
  const request = popupMode.value
    ? { current_country: country, ...cacheChanges, ...chromeChanges }
    : (() => {
        if (editableHttpSettings.value.port && port.value && (port.value < 1 || port.value > 65535)) {
          localError.value = t('settings.portInvalid')
          return null
        }

        const root = entrypointRoot.value.trim()
        if (editableHttpSettings.value.root && root && (root.startsWith('/') || root.split('/').some((segment) => !segment))) {
          localError.value = t('settings.rootInvalid')
          return null
        }

        const proxy = settings.value?.proxy
        if (proxy && proxyDraft.value.enabled && (!Number.isInteger(proxyDraft.value.server_port) || !proxyDraft.value.server_port || proxyDraft.value.server_port < 1 || proxyDraft.value.server_port > 65535)) {
          localError.value = t('settings.portInvalid')
          return null
        }
        return {
          ...(proxy ? { proxy: {
            ...(proxy.enabled_source !== 'command_line' ? { enabled: proxyDraft.value.enabled } : {}),
            ...(proxy.server_port_source !== 'command_line' ? { server_port: proxyDraft.value.server_port } : {}),
            ...(proxy.network_mode_source !== 'command_line' ? { network_mode: proxyDraft.value.network_mode } : {}),
          } } : {}),
          ...(editableHttpSettings.value.port ? { server_port: port.value ?? undefined } : {}),
          ...(editableHttpSettings.value.network
            ? { network_mode: networkMode.value as 'local' | 'private' | 'public' }
            : {}),
          // An explicit empty string tells the backend to clear the persisted root.
          ...(editableHttpSettings.value.root ? { entrypoint_root: root } : {}),
          current_country: country,
          ...cacheChanges,
          ...chromeChanges,
        }
      })()

  if (request === null) {
    return
  }

  const result = await updateSettings(request)

  if (!result) {
    localError.value = error.value?.message ?? t('error.unknown')
    return
  }

  if (result.restart_required) {
    // Hot application unavailable (desktop mode or no REST handle).
    successMessage.value = t('settings.saved')
    await loadSettings()
    return
  }

  if (result.apply_error) {
    localError.value = result.apply_error
    await loadSettings()
    return
  }

  successMessage.value = t('settings.appliedHot')
  if (result.admin_url && redirectToAnotherBase(result.admin_url)) {
    scheduleRedirect(result.admin_url)
  } else {
    await loadSettings()
  }
}

async function handleChangePassword(): Promise<void> {
  passwordError.value = null
  passwordSuccess.value = null

  if (newPassword.value.length < 8) {
    passwordError.value = t('adminPassword.tooShort')
    return
  }

  if (newPassword.value !== confirmPassword.value) {
    passwordError.value = t('adminPassword.mismatch')
    return
  }

  const needsCurrent = passwordConfigured.value
  if (needsCurrent && !currentPassword.value) {
    passwordError.value = t('adminPassword.required')
    return
  }

  const success = await setAdminPassword(
    needsCurrent ? currentPassword.value : undefined,
    newPassword.value,
  )

  if (success) {
    passwordSuccess.value = t('adminPassword.saved')
    currentPassword.value = ''
    newPassword.value = ''
    confirmPassword.value = ''
    await loadSettings()
  } else {
    passwordError.value = error.value?.message ?? t('error.unknown')
  }
}

onMounted(() => {
  loadSettings()
})
</script>

<template>
  <v-container fluid>
    <div>
      <h1 class="text-h4 mb-2">{{ t('settings.title') }}</h1>
      <p class="text-body-1 text-medium-emphasis mb-4">
        {{ t('settings.description') }}
      </p>
      <v-alert v-if="localError" type="error" variant="tonal" class="mb-4" :text="localError" />
      <v-alert v-if="successMessage" closable :close-label="t('common.close')" @click:close="successMessage = null" type="success" variant="tonal" class="mb-4" :text="successMessage" />
      <v-alert v-if="redirectTarget" type="info" variant="tonal" class="mb-4" :text="t('settings.redirectNotice', { url: redirectTarget })" />
      <div class="d-flex justify-end mb-4">
        <v-btn color="primary" variant="elevated" :loading="isLoading" @click="handleSaveSettings">
          {{ t('settings.save') }}
        </v-btn>
      </div>
      <div class="settings-layout" :class="{ 'settings-layout--popup': popupMode }">
        <v-card v-if="!popupMode && hasEditableHttpSettings" variant="outlined">
          <v-card-title>{{ t('settings.serverGroup') }}</v-card-title>
          <v-card-text>
            <v-text-field v-if="editableHttpSettings.port" v-model.number="port" :label="t('settings.serverPort')" :placeholder="t('settings.serverPortPlaceholder')" type="number" variant="outlined" :hint="settings ? sourceHint(settings.server_port_source) : undefined" persistent-hint />
            <v-select v-if="editableHttpSettings.network" v-model="networkMode" :label="t('settings.networkMode')" :items="networkModes" variant="outlined" class="mt-4" :hint="settings ? sourceHint(settings.network_mode_source) : undefined" persistent-hint />
            <v-alert v-if="editableHttpSettings.network && networkMode === 'public'" type="warning" variant="tonal" class="mt-2" :text="t('settings.publicHttpWarning')" />
            <v-alert v-if="editableHttpSettings.network && networkMode === 'local'" type="info" variant="tonal" class="mt-2" :text="t('settings.localModeWarning')" />
            <v-text-field v-if="editableHttpSettings.root" v-model="entrypointRoot" :label="t('settings.entrypointRoot')" :placeholder="t('settings.entrypointRootPlaceholder')" variant="outlined" class="mt-4" :hint="settings ? sourceHint(settings.entrypoint_root_source) : undefined" persistent-hint />
          </v-card-text>
        </v-card>
        <ProfileQuotaSection />
        <ProxySettingsSection v-if="!popupMode && settings?.proxy" v-model="proxyDraft" :settings="settings.proxy" :loading="isLoading" />
        <v-card variant="outlined">
          <v-card-title>{{ t('settings.applicationGroup') }}</v-card-title>
          <v-card-text>
            <v-text-field v-model="currentCountry" :label="t('settings.currentCountry')" :placeholder="t('settings.currentCountryPlaceholder')" variant="outlined" :hint="settings ? sourceHint(settings.current_country_source) : undefined" persistent-hint />
            <v-text-field v-model="chromeExecutable" :disabled="!editableChromeExecutable" :label="t('settings.chromeExecutable')" :placeholder="t('settings.chromeExecutablePlaceholder')" variant="outlined" class="mt-4" :hint="chromeExecutableHint" persistent-hint />
            <v-row v-for="field in [
              { id: 'block', label: 'cacheBlockSizeBytes', state: cacheBlockSize, source: settings?.cache_block_size_bytes_source },
              { id: 'disk', label: 'cacheMaxDiskBytes', state: cacheMaxDisk, source: settings?.cache_max_disk_bytes_source },
              { id: 'memory', label: 'cacheMaxMemoryBytes', state: cacheMaxMemory, source: settings?.cache_max_memory_bytes_source },
            ]" :key="field.id" align="center" class="mt-4" dense>
              <v-col cols="12" sm="7">
                <v-text-field v-model.number="field.state.display.value" :label="t(`settings.${field.label}`)" :min="0" :step="field.state.stepDisplay.value" type="number" variant="outlined" hide-details />
              </v-col>
              <v-col cols="12" sm="5">
                <v-select v-model="field.state.unit.value" :items="cacheUnitItems" variant="outlined" hide-details />
              </v-col>
            </v-row>
          </v-card-text>
        </v-card>
        <v-card v-if="!popupMode" variant="outlined">
          <v-card-title>{{ t('adminPassword.title') }}</v-card-title>
          <v-card-text>
            <v-alert v-if="passwordError" type="error" variant="tonal" class="mb-4" :text="passwordError" />
            <v-alert v-if="passwordSuccess" closable :close-label="t('common.close')" @click:close="passwordSuccess = null" type="success" variant="tonal" class="mb-4" :text="passwordSuccess" />
            <v-form @submit.prevent="handleChangePassword">
              <v-text-field v-if="passwordConfigured" v-model="currentPassword" :label="t('adminPassword.currentPassword')" :placeholder="t('adminPassword.currentPasswordPlaceholder')" type="password" variant="outlined" autocomplete="current-password" />
              <v-text-field v-model="newPassword" :label="t('adminPassword.newPassword')" :placeholder="t('adminPassword.newPasswordPlaceholder')" type="password" variant="outlined" autocomplete="new-password" class="mt-2" />
              <v-text-field v-model="confirmPassword" :label="t('adminPassword.confirmPassword')" :placeholder="t('adminPassword.confirmPasswordPlaceholder')" type="password" variant="outlined" autocomplete="new-password" class="mt-2" />
            </v-form>
          </v-card-text>
          <v-card-actions>
            <v-spacer />
            <v-btn color="primary" variant="elevated" :loading="isLoading" @click="handleChangePassword">
              {{ t('adminPassword.save') }}
            </v-btn>
          </v-card-actions>
        </v-card>
      </div>
    </div>
  </v-container>
</template>

<style scoped>
.settings-layout {
  columns: 540px 3;
  column-gap: 24px;
}

.settings-layout > * {
  display: inline-block;
  width: 100%;
  margin-bottom: 24px;
  break-inside: avoid;
  vertical-align: top;
}

.settings-layout--popup {
  column-count: 1;
}
</style>
