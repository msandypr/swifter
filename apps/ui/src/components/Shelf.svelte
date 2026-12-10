<script lang="ts">
  import { onMount } from 'svelte';
  import { envToLines, getDxvkHudMode, parseEnvLines, setDxvkHudMode } from '$lib/env-utils';
  import {
    listInstalledApps,
    launchInstalledApp,
    openInFinder,
    scanAvailableExesInApp,
    updateAppConfig,
    uninstallPackagedApp,
    type InstalledAppInfo
  } from '$lib/tauri-bridge';
  import {
    Activity,
    AlertCircle,
    AlertTriangle,
    AppWindow,
    Check,
    ChevronDown,
    Cpu,
    FileCode2,
    FolderOpen,
    Layers,
    Library,
    Monitor,
    PackagePlus,
    RefreshCw,
    Rocket,
    SlidersHorizontal,
    Terminal,
    Trash2,
    X
  } from 'lucide-svelte';

  let { onNavigatePacker }: { onNavigatePacker: () => void } = $props();

  let apps = $state<InstalledAppInfo[]>([]);
  let isLoading = $state(true);
  let errorMsg = $state('');

  // App Options Modal state
  let isSettingsOpen = $state(false);
  let selectedApp = $state<InstalledAppInfo | null>(null);
  let availableExes = $state<string[]>([]);
  let isScanningExes = $state(false);
  let chosenExe = $state('');
  let chosenBackend = $state('DXVK');
  let chosenLaunchArgs = $state('');
  let chosenEnvVars = $state('');
  let chosenRetina = $state(true);
  let chosenDpi = $state(144);
  let showEnvEditor = $state(false);
  let isSaving = $state(false);
  let updateStatusMsg = $state('');
  let updateIsError = $state(false);

  // Uninstall & Launch feedback state
  let isConfirmUninstallOpen = $state(false);
  let isUninstalling = $state(false);
  let launchingBundlePath = $state<string | null>(null);
  let launchResetTimer: ReturnType<typeof setTimeout> | null = null;

  const backendOptions = [
    { id: 'DXVK', label: 'DXVK', subtitle: 'DX 9-11', icon: Layers },
    { id: 'D3DMetal', label: 'D3DMetal', subtitle: 'DX 11/12', icon: Cpu },
    { id: 'Vanilla', label: 'Vanilla', subtitle: 'OpenGL', icon: Monitor }
  ] as const;

  const dpiOptions = [
    { value: 96, label: '100%', detail: '96 DPI' },
    { value: 120, label: '125%', detail: '120 DPI' },
    { value: 144, label: '150%', detail: '144 DPI' },
    { value: 192, label: '200%', detail: '192 DPI' }
  ] as const;

  const hasChanges = $derived(
    Boolean(selectedApp) &&
      (chosenExe !== (selectedApp?.target_exe || '') ||
        chosenBackend !== (selectedApp?.backend || 'DXVK') ||
        chosenLaunchArgs !== (selectedApp?.launch_args || '') ||
        chosenEnvVars !== envToLines(selectedApp?.custom_env) ||
        chosenRetina !==
          (selectedApp?.enable_retina !== undefined ? selectedApp.enable_retina : true) ||
        chosenDpi !== (selectedApp?.dpi !== undefined ? selectedApp.dpi : 144))
  );

  async function loadApps() {
    isLoading = true;
    errorMsg = '';
    try {
      apps = await listInstalledApps();
    } catch (err: unknown) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      isLoading = false;
    }
  }

  async function handleLaunchApp(app: InstalledAppInfo) {
    if (launchingBundlePath === app.bundle_path) return;
    launchingBundlePath = app.bundle_path;
    errorMsg = '';
    if (launchResetTimer) clearTimeout(launchResetTimer);
    try {
      await launchInstalledApp(app.bundle_path);
      launchResetTimer = setTimeout(() => {
        if (launchingBundlePath === app.bundle_path) {
          launchingBundlePath = null;
        }
      }, 2200);
    } catch (err: unknown) {
      launchingBundlePath = null;
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleOpenSettingsModal(app: InstalledAppInfo) {
    selectedApp = app;
    isSettingsOpen = true;
    isScanningExes = true;
    updateStatusMsg = '';
    updateIsError = false;
    availableExes = [];
    chosenExe = app.target_exe || '';
    chosenBackend = app.backend || 'DXVK';
    chosenLaunchArgs = app.launch_args || '';
    chosenEnvVars = envToLines(app.custom_env);
    chosenRetina = app.enable_retina !== undefined ? app.enable_retina : true;
    chosenDpi = app.dpi !== undefined ? app.dpi : 144;
    showEnvEditor = chosenEnvVars.trim().length > 0;

    try {
      const exes = await scanAvailableExesInApp(app.bundle_path);
      availableExes = exes;
      if (!chosenExe && exes.length > 0) {
        chosenExe = exes[0];
      }
    } catch (err: unknown) {
      updateStatusMsg = err instanceof Error ? err.message : String(err);
      updateIsError = true;
    } finally {
      isScanningExes = false;
    }
  }

  async function handleSaveAll() {
    if (!selectedApp || !hasChanges || isSaving) return;
    isSaving = true;
    updateStatusMsg = '';
    updateIsError = false;

    try {
      const envObj = parseEnvLines(chosenEnvVars);
      await updateAppConfig(
        selectedApp.bundle_path,
        chosenExe.trim() || null,
        chosenBackend || null,
        chosenLaunchArgs,
        envObj,
        chosenRetina,
        chosenDpi
      );

      selectedApp = {
        ...selectedApp,
        target_exe: chosenExe.trim() || selectedApp.target_exe,
        backend: chosenBackend,
        launch_args: chosenLaunchArgs,
        custom_env: envObj,
        enable_retina: chosenRetina,
        dpi: chosenDpi
      };
      updateStatusMsg = 'Configuration saved.';
      updateIsError = false;
      await loadApps();
    } catch (err: unknown) {
      updateStatusMsg = err instanceof Error ? err.message : String(err);
      updateIsError = true;
    } finally {
      isSaving = false;
    }
  }

  async function handleConfirmUninstall() {
    if (!selectedApp) return;
    isUninstalling = true;
    try {
      await uninstallPackagedApp(selectedApp.bundle_path);
      isConfirmUninstallOpen = false;
      isSettingsOpen = false;
      await loadApps();
    } catch (err: unknown) {
      updateStatusMsg = err instanceof Error ? err.message : String(err);
      updateIsError = true;
    } finally {
      isUninstalling = false;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    if (isConfirmUninstallOpen && !isUninstalling) {
      isConfirmUninstallOpen = false;
    } else if (isSettingsOpen && !isSaving) {
      isSettingsOpen = false;
    }
  }

  onMount(() => {
    loadApps();
  });
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="w-full flex flex-col space-y-4 pb-6 text-zinc-200">
  <!-- Compact Top Bar -->
  <div class="flex items-center justify-between gap-3">
    <span class="inline-flex items-center gap-2 text-xs text-zinc-400">
      <Library class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
      <span>{apps.length} packaged {apps.length === 1 ? 'app' : 'apps'}</span>
    </span>

    <button
      type="button"
      onclick={loadApps}
      disabled={isLoading}
      class="inline-flex items-center gap-1.5 min-h-[32px] px-2.5 py-1 rounded-lg border border-white/[0.08] bg-[#161618] hover:bg-white/[0.07] text-xs font-medium text-zinc-200 transition-colors disabled:opacity-50"
    >
      <RefreshCw class="w-3 h-3 {isLoading ? 'animate-spin' : ''}" aria-hidden="true" />
      <span>Refresh</span>
    </button>
  </div>

  {#if errorMsg}
    <div class="p-3.5 rounded-xl bg-[#18181b] border border-rose-500/35 flex items-center justify-between gap-3 text-xs text-rose-200">
      <span class="inline-flex items-center gap-2 min-w-0">
        <AlertCircle class="w-4 h-4 text-rose-400 shrink-0" aria-hidden="true" />
        <span class="truncate">{errorMsg}</span>
      </span>
      <button
        type="button"
        onclick={loadApps}
        class="px-2.5 py-1 rounded-lg bg-white/[0.08] hover:bg-white/[0.14] text-zinc-100 text-[11px] font-medium shrink-0 transition-colors"
      >
        Retry
      </button>
    </div>
  {/if}

  {#if isLoading && apps.length === 0}
    <div class="rounded-xl border border-white/[0.08] bg-[#161618] flex flex-col items-center justify-center p-14 space-y-2.5 text-zinc-400">
      <div class="w-5 h-5 border-2 border-zinc-300 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
      <span class="text-xs">Scanning Applications folder...</span>
    </div>
  {:else if apps.length === 0}
    <div class="rounded-xl p-10 flex flex-col items-center justify-center text-center space-y-3.5 border border-white/[0.08] bg-[#161618]">
      <div class="w-11 h-11 rounded-xl bg-[#111113] border border-white/[0.08] flex items-center justify-center">
        <Library class="w-5 h-5 text-zinc-400" aria-hidden="true" />
      </div>
      <div class="space-y-1">
        <h3 class="text-sm font-semibold text-zinc-100">No packaged apps yet</h3>
        <p class="text-xs text-zinc-400 max-w-sm leading-relaxed">
          Drop a Windows .exe or game folder in Install to create your first Mac app.
        </p>
      </div>
      <button
        type="button"
        onclick={onNavigatePacker}
        class="inline-flex items-center gap-2 min-h-[36px] px-4 py-2 rounded-lg bg-zinc-100 hover:bg-white text-xs font-semibold text-zinc-950 transition-colors"
      >
        <PackagePlus class="w-4 h-4" aria-hidden="true" />
        <span>Install an App</span>
      </button>
    </div>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 gap-3 w-full">
      {#each apps as app}
        {@const BackendIcon =
          app.backend === 'D3DMetal' ? Cpu : app.backend === 'Vanilla' ? Monitor : Layers}
        <div class="rounded-xl p-3.5 border border-white/[0.08] bg-[#161618] hover:border-white/[0.15] transition-colors flex flex-col gap-3">
          <div class="flex items-center justify-between gap-3">
            <div class="flex items-center gap-3 min-w-0">
              <div class="w-11 h-11 rounded-xl bg-[#111113] border border-white/[0.08] flex items-center justify-center shrink-0 overflow-hidden p-1">
                {#if app.icon_data_url}
                  <img
                    src={app.icon_data_url}
                    alt={app.name}
                    width="44"
                    height="44"
                    class="w-full h-full object-contain rounded-lg"
                  />
                {:else}
                  <AppWindow class="w-5 h-5 text-zinc-400" aria-hidden="true" />
                {/if}
              </div>
              <div class="min-w-0">
                <h4 class="text-sm font-semibold text-zinc-100 truncate" title={app.name}>
                  {app.name}
                </h4>
                <div class="flex items-center gap-1 text-[11px] font-mono text-zinc-400 min-w-0">
                  <FileCode2 class="w-3 h-3 shrink-0 text-zinc-400" aria-hidden="true" />
                  <span class="truncate" title={app.target_exe}>
                    {app.target_exe ? app.target_exe.split('/').pop() : 'app.exe'}
                  </span>
                </div>
              </div>
            </div>

            <span class="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-[#111113] text-zinc-300 border border-white/[0.08] shrink-0">
              <BackendIcon class="w-3 h-3 text-zinc-400" aria-hidden="true" />
              <span>{app.backend}</span>
            </span>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              disabled={launchingBundlePath === app.bundle_path}
              onclick={() => handleLaunchApp(app)}
              class="flex-1 inline-flex items-center justify-center gap-1.5 min-h-[36px] px-3 py-1.5 rounded-lg bg-zinc-100 hover:bg-white active:scale-[0.98] disabled:opacity-75 text-xs font-semibold text-zinc-950 transition-all"
            >
              {#if launchingBundlePath === app.bundle_path}
                <RefreshCw class="w-3.5 h-3.5 text-zinc-950 animate-spin" aria-hidden="true" />
                <span>Launching...</span>
              {:else}
                <Rocket class="w-3.5 h-3.5 text-zinc-950" aria-hidden="true" />
                <span>Launch</span>
              {/if}
            </button>

            <button
              type="button"
              onclick={() => handleOpenSettingsModal(app)}
              class="flex-1 inline-flex items-center justify-center gap-1.5 min-h-[36px] px-3 py-1.5 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-xs font-medium text-zinc-200 border border-white/[0.09] transition-colors"
            >
              <SlidersHorizontal class="w-3.5 h-3.5 text-zinc-300" aria-hidden="true" />
              <span>Options</span>
            </button>

            <button
              type="button"
              onclick={() => openInFinder(app.bundle_path)}
              aria-label="Reveal {app.name} in Finder"
              title="Reveal in Finder"
              class="inline-flex items-center justify-center w-9 min-h-[36px] rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-300 hover:text-zinc-100 border border-white/[0.09] transition-colors shrink-0"
            >
              <FolderOpen class="w-3.5 h-3.5" aria-hidden="true" />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}

  <!-- Simplified App Options Modal -->
  {#if isSettingsOpen && selectedApp}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75 backdrop-blur-sm"
      onclick={(e) => {
        if (e.target === e.currentTarget && !isSaving) isSettingsOpen = false;
      }}
      role="presentation"
    >
      <div
        class="w-full max-w-lg max-h-[86vh] rounded-2xl bg-[#18181b] shadow-2xl border border-white/[0.1] flex flex-col overflow-hidden"
        role="dialog"
        aria-labelledby="options-modal-title"
        aria-modal="true"
      >
        <!-- Header -->
        <div class="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between gap-3 shrink-0">
          <div class="flex items-center gap-3 min-w-0">
            <div class="w-10 h-10 rounded-xl bg-[#111113] border border-white/[0.08] flex items-center justify-center shrink-0 overflow-hidden p-1">
              {#if selectedApp.icon_data_url}
                <img
                  src={selectedApp.icon_data_url}
                  alt={selectedApp.name}
                  width="40"
                  height="40"
                  class="w-full h-full object-contain rounded-lg"
                />
              {:else}
                <AppWindow class="w-5 h-5 text-zinc-400" aria-hidden="true" />
              {/if}
            </div>
            <div class="min-w-0">
              <h3 id="options-modal-title" class="text-sm font-semibold text-zinc-100 truncate">
                {selectedApp.name}
              </h3>
              <p class="text-[11px] text-zinc-400">App Options</p>
            </div>
          </div>

          <button
            type="button"
            onclick={() => (isSettingsOpen = false)}
            disabled={isSaving}
            aria-label="Close Options"
            class="p-1.5 text-zinc-400 hover:text-zinc-100 rounded-lg hover:bg-white/[0.06] transition-colors shrink-0"
          >
            <X class="w-4 h-4" aria-hidden="true" />
          </button>
        </div>

        <!-- Unified Scrollable Settings Panel -->
        <div class="flex-1 min-h-0 overflow-y-auto divide-y divide-white/[0.06] text-xs overscroll-contain">
          <!-- Bundle Location -->
          <div class="px-5 py-3 flex items-center justify-between gap-3 bg-[#151518]">
            <div class="flex items-center gap-2 min-w-0">
              <FolderOpen class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
              <span class="font-mono text-[11px] text-zinc-300 truncate" title={selectedApp.bundle_path}>
                {selectedApp.bundle_path}
              </span>
            </div>
            <button
              type="button"
              onclick={() => openInFinder(selectedApp?.bundle_path || '')}
              class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-[11px] font-medium border border-white/[0.09] transition-colors shrink-0"
            >
              <FolderOpen class="w-3 h-3 text-zinc-400" aria-hidden="true" />
              <span>Finder</span>
            </button>
          </div>

          <!-- Target Executable -->
          <div class="px-5 py-3.5 space-y-1.5">
            <div class="flex items-center justify-between gap-2">
              <label for="shelf-target-exe" class="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
                <FileCode2 class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                <span>Target Executable</span>
              </label>
              {#if isScanningExes}
                <span class="inline-flex items-center gap-1.5 text-[11px] text-zinc-400">
                  <span class="w-3 h-3 border-2 border-zinc-400 border-t-transparent rounded-full animate-spin" aria-hidden="true"></span>
                  <span>Scanning...</span>
                </span>
              {/if}
            </div>

            {#if availableExes.length > 1}
              <div class="relative">
                <select
                  id="shelf-target-exe"
                  bind:value={chosenExe}
                  class="w-full h-9 pl-3 pr-8 rounded-lg glass-input text-xs font-mono text-zinc-100 appearance-none"
                >
                  {#each availableExes as exe}
                    <option value={exe} class="bg-zinc-900 text-zinc-100">{exe}</option>
                  {/each}
                </select>
                <ChevronDown
                  class="w-3.5 h-3.5 text-zinc-400 pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2"
                  aria-hidden="true"
                />
              </div>
            {:else}
              <input
                id="shelf-target-exe"
                type="text"
                bind:value={chosenExe}
                class="w-full h-9 px-3 rounded-lg glass-input text-xs font-mono text-zinc-100"
              />
            {/if}
          </div>

          <!-- Graphics Engine -->
          <div class="px-5 py-3.5 space-y-2">
            <div class="flex items-center gap-1.5 text-xs font-medium text-zinc-200">
              <Layers class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              <span>Graphics Engine</span>
            </div>

            <div class="grid grid-cols-3 gap-2">
              {#each backendOptions as option}
                {@const OptionIcon = option.icon}
                {@const isSelected = chosenBackend === option.id}
                <button
                  type="button"
                  onclick={() => (chosenBackend = option.id)}
                  class="flex items-center gap-2 p-2.5 rounded-lg border text-left transition-colors
                    {isSelected
                      ? 'border-zinc-300 bg-white/[0.08] text-zinc-100'
                      : 'border-white/[0.07] hover:border-white/[0.15] bg-[#111113]/60 text-zinc-300'}"
                >
                  <OptionIcon
                    class="w-3.5 h-3.5 shrink-0 {isSelected ? 'text-zinc-100' : 'text-zinc-400'}"
                    aria-hidden="true"
                  />
                  <span class="min-w-0">
                    <span class="block text-xs font-semibold truncate">{option.label}</span>
                    <span class="block text-[10px] font-mono text-zinc-400 truncate">{option.subtitle}</span>
                  </span>
                </button>
              {/each}
            </div>

            {#if chosenBackend === 'D3DMetal'}
              <div class="flex items-start gap-2 text-[11px] text-amber-300/90 bg-amber-500/10 px-2.5 py-2 rounded-lg border border-amber-500/25">
                <AlertTriangle class="w-3.5 h-3.5 text-amber-400 shrink-0 mt-0.5" aria-hidden="true" />
                <span>D3DMetal requires Apple Silicon and GPTK libraries in the active Wine runtime.</span>
              </div>
            {/if}
          </div>

          <!-- Display & High-DPI -->
          <div class="px-5 py-3.5 space-y-2.5">
            <div class="flex items-center justify-between gap-2">
              <span class="inline-flex items-center gap-1.5 text-xs font-medium text-zinc-200">
                <Monitor class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                <span>Display &amp; Scaling</span>
              </span>
              <label class="inline-flex items-center gap-2 text-xs text-zinc-200 cursor-pointer">
                <input
                  type="checkbox"
                  bind:checked={chosenRetina}
                  class="w-4 h-4 rounded accent-zinc-300"
                />
                <span>Retina 2x</span>
              </label>
            </div>

            <div class="grid grid-cols-4 gap-2">
              {#each dpiOptions as opt}
                <button
                  type="button"
                  onclick={() => (chosenDpi = opt.value)}
                  class="py-1.5 px-2 rounded-lg border text-center transition-colors
                    {chosenDpi === opt.value
                      ? 'border-zinc-300 bg-white/[0.08] text-zinc-100'
                      : 'border-white/[0.07] hover:border-white/[0.15] bg-[#111113]/60 text-zinc-300'}"
                >
                  <span class="block text-xs font-semibold">{opt.label}</span>
                  <span class="block text-[10px] font-mono text-zinc-400">{opt.detail}</span>
                </button>
              {/each}
            </div>
          </div>

          <!-- Launch & Environment -->
          <div class="px-5 py-3.5 space-y-2.5">
            <div class="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <div class="sm:col-span-2">
                <label for="shelf-launch-args" class="flex items-center gap-1.5 text-xs font-medium text-zinc-200 mb-1">
                  <Terminal class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                  <span>Launch Arguments</span>
                </label>
                <input
                  id="shelf-launch-args"
                  type="text"
                  bind:value={chosenLaunchArgs}
                  placeholder="e.g. -novid -windowed"
                  class="w-full h-9 px-3 rounded-lg glass-input text-xs font-mono text-zinc-100"
                />
              </div>

              <div>
                <label for="shelf-dxvk-hud" class="flex items-center gap-1.5 text-xs font-medium text-zinc-200 mb-1">
                  <Activity class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                  <span>DXVK HUD</span>
                </label>
                <div class="relative">
                  <select
                    id="shelf-dxvk-hud"
                    value={getDxvkHudMode(chosenEnvVars)}
                    onchange={(e) => (chosenEnvVars = setDxvkHudMode(chosenEnvVars, e.currentTarget.value))}
                    class="w-full h-9 pl-3 pr-8 rounded-lg glass-input text-xs text-zinc-100 appearance-none"
                  >
                    <option value="off" class="bg-zinc-900 text-zinc-100">Off</option>
                    <option value="fps" class="bg-zinc-900 text-zinc-100">FPS Only</option>
                    <option value="fps,devinfo" class="bg-zinc-900 text-zinc-100">FPS + GPU</option>
                    <option value="full" class="bg-zinc-900 text-zinc-100">Full HUD</option>
                  </select>
                  <ChevronDown
                    class="w-3.5 h-3.5 text-zinc-400 pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2"
                    aria-hidden="true"
                  />
                </div>
              </div>
            </div>

            <div class="space-y-1.5">
              <button
                type="button"
                aria-expanded={showEnvEditor}
                onclick={() => (showEnvEditor = !showEnvEditor)}
                class="inline-flex items-center gap-1.5 text-[11px] font-medium text-zinc-400 hover:text-zinc-200 transition-colors"
              >
                <ChevronDown
                  class="w-3 h-3 transition-transform duration-150 {showEnvEditor ? 'rotate-180' : ''}"
                  aria-hidden="true"
                />
                <span>{showEnvEditor ? 'Hide environment variables' : 'Edit environment variables'}</span>
              </button>

              {#if showEnvEditor}
                <textarea
                  aria-label="Custom environment variables"
                  bind:value={chosenEnvVars}
                  rows={2}
                  placeholder="KEY=VALUE (one per line)"
                  class="w-full p-2.5 rounded-lg glass-input text-xs font-mono text-zinc-100 resize-y"
                ></textarea>
              {/if}
            </div>
          </div>
        </div>

        <!-- Unified Footer -->
        <div class="px-5 py-3.5 border-t border-white/[0.08] bg-[#151518] space-y-2.5 shrink-0">
          {#if updateStatusMsg}
            <div class="flex items-center gap-1.5 text-xs font-mono {updateIsError ? 'text-rose-300' : 'text-emerald-300'}">
              {#if !updateIsError}
                <Check class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
              {:else}
                <AlertCircle class="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
              {/if}
              <span>{updateStatusMsg}</span>
            </div>
          {/if}

          <div class="flex items-center justify-between gap-2">
            <button
              type="button"
              onclick={() => (isConfirmUninstallOpen = true)}
              disabled={isSaving}
              class="inline-flex items-center gap-1.5 min-h-[36px] px-3 py-1.5 rounded-lg text-xs font-medium text-rose-300 hover:text-rose-200 bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/25 transition-colors disabled:opacity-40"
            >
              <Trash2 class="w-3.5 h-3.5" aria-hidden="true" />
              <span>Uninstall</span>
            </button>

            <div class="flex items-center gap-2">
              <button
                type="button"
                onclick={() => (isSettingsOpen = false)}
                disabled={isSaving}
                class="min-h-[36px] px-3.5 py-1.5 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-xs font-medium border border-white/[0.09] transition-colors disabled:opacity-40"
              >
                Close
              </button>

              <button
                type="button"
                onclick={handleSaveAll}
                disabled={!hasChanges || isSaving}
                class="inline-flex items-center gap-1.5 min-h-[36px] px-4 py-1.5 rounded-lg bg-zinc-100 hover:bg-white text-zinc-950 font-semibold text-xs transition-colors disabled:opacity-40"
              >
                {#if isSaving}
                  <span class="w-3.5 h-3.5 border-2 border-zinc-900 border-t-transparent rounded-full animate-spin" aria-hidden="true"></span>
                  <span>Saving...</span>
                {:else}
                  <Check class="w-3.5 h-3.5" aria-hidden="true" />
                  <span>Save Changes</span>
                {/if}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  {/if}

  <!-- Confirm Uninstall Modal -->
  {#if isConfirmUninstallOpen && selectedApp}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75"
      onclick={(e) => {
        if (e.target === e.currentTarget && !isUninstalling) isConfirmUninstallOpen = false;
      }}
      role="presentation"
    >
      <div
        class="w-full max-w-sm rounded-2xl bg-[#18181b] p-5 shadow-2xl border border-white/[0.1] space-y-4"
        role="dialog"
        aria-labelledby="uninstall-modal-title"
        aria-modal="true"
      >
        <div class="flex items-start gap-3">
          <div class="w-9 h-9 rounded-xl bg-[#111113] border border-rose-500/30 flex items-center justify-center text-rose-400 shrink-0">
            <Trash2 class="w-4 h-4" aria-hidden="true" />
          </div>
          <div>
            <h3 id="uninstall-modal-title" class="text-sm font-semibold text-zinc-100">
              Uninstall {selectedApp.name}?
            </h3>
            <p class="text-xs text-zinc-400 mt-0.5 leading-relaxed">
              This removes the .app bundle and its isolated micro-prefix from your Mac.
            </p>
          </div>
        </div>

        <div class="flex items-center gap-2 pt-1">
          <button
            type="button"
            onclick={handleConfirmUninstall}
            disabled={isUninstalling}
            class="flex-1 min-h-[36px] py-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold transition-colors disabled:opacity-50"
          >
            {isUninstalling ? 'Uninstalling...' : 'Yes, Uninstall'}
          </button>
          <button
            type="button"
            onclick={() => (isConfirmUninstallOpen = false)}
            disabled={isUninstalling}
            class="min-h-[36px] px-4 py-2 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] text-zinc-200 text-xs font-medium border border-white/[0.09] transition-colors"
          >
            Cancel
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>
