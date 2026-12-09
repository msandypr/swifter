<script lang="ts">
  import { runInstallerInPrefix, type SwifterInspection } from '$lib/tauri-bridge';
  import {
    Activity,
    AlertTriangle,
    AppWindow,
    ArrowLeft,
    ChevronDown,
    Cpu,
    FileCode2,
    Folder,
    Gamepad2,
    Gauge,
    HardDrive,
    Layers,
    Lock,
    Monitor,
    Package,
    Play,
    ShieldAlert,
    SlidersHorizontal,
    Terminal
  } from 'lucide-svelte';

  let {
    inspection,
    hasD3DMetal = false,
    onPack,
    onTestRun,
    onBack,
    isPacking = false,
    isDryRunning = false
  }: {
    inspection: SwifterInspection;
    hasD3DMetal?: boolean;
    onPack: (options: {
      appName: string;
      targetExe?: string;
      backend: string;
      enableMsync: boolean;
      copyFiles: boolean;
      launchArgs?: string;
      customEnv?: Record<string, string>;
      enableRetina?: boolean;
      dpi?: number;
    }) => void;
    onTestRun: (
      exePath: string,
      backend: string,
      launchArgs?: string,
      customEnv?: Record<string, string>
    ) => void;
    onBack: () => void;
    isPacking?: boolean;
    isDryRunning?: boolean;
  } = $props();

  let appName = $state('');
  let selectedBackend = $state('DXVK');
  let enableMsync = $state(true);
  let copyFiles = $state(false);
  let enableRetina = $state(true);
  let dpi = $state(144);
  let launchArgs = $state('');
  let customEnvText = $state('');
  let showAdvanced = $state(false);

  let selectedTargetExe = $state('');
  let isRunningInstaller = $state(false);
  let installerDiscoveredExes = $state<string[]>([]);
  let installerMessage = $state('');

  const backendOptions = [
    {
      id: 'DXVK',
      label: 'DXVK',
      subtitle: 'DirectX 9-11 via MoltenVK',
      icon: Layers
    },
    {
      id: 'D3DMetal',
      label: 'Apple D3DMetal',
      subtitle: 'DirectX 11/12 via GPTK',
      icon: Cpu
    },
    {
      id: 'Vanilla',
      label: 'Vanilla Wine',
      subtitle: 'OpenGL & legacy apps',
      icon: Monitor
    }
  ] as const;

  const dpiOptions = [
    { value: 96, label: '100%', detail: '96 DPI' },
    { value: 120, label: '125%', detail: '120 DPI' },
    { value: 144, label: '150%', detail: '144 DPI' },
    { value: 192, label: '200%', detail: '192 DPI' }
  ] as const;

  function parseEnvLines(text: string): Record<string, string> {
    const result: Record<string, string> = {};
    for (const line of text.split('\n')) {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith('#')) continue;
      const eqIdx = trimmed.indexOf('=');
      if (eqIdx > 0) {
        const k = trimmed.slice(0, eqIdx).trim();
        const v = trimmed.slice(eqIdx + 1).trim();
        if (k) result[k] = v;
      }
    }
    return result;
  }

  function getDxvkHudMode(envText: string): string {
    const match = envText.match(/^\s*DXVK_HUD\s*=\s*([^\r\n]+)/m);
    return match ? match[1].trim() : 'off';
  }

  function setDxvkHudMode(envText: string, mode: string): string {
    const filtered = envText
      .split('\n')
      .filter((l) => !l.trim().startsWith('DXVK_HUD=') && l.trim().length > 0);
    if (mode !== 'off') {
      filtered.push(`DXVK_HUD=${mode}`);
    }
    return filtered.join('\n');
  }

  function toRelativeExe(exePath: string, rootPath: string): string {
    const normRoot = rootPath.replace(/[\\/]+$/, '');
    if (normRoot && (exePath.startsWith(normRoot + '/') || exePath.startsWith(normRoot + '\\'))) {
      return exePath.slice(normRoot.length + 1);
    }
    return exePath;
  }

  function resolveDryRunExePath(selected: string): string {
    if (!selected) return inspection.target_exe_path;
    if (selected.startsWith('/')) return selected;
    if (selected.startsWith('drive_c/')) return inspection.target_exe_path;
    const normRoot = inspection.game_folder_path.replace(/[\\/]+$/, '');
    return `${normRoot}/${selected}`;
  }

  $effect(() => {
    appName = inspection.app_display_name;
    selectedBackend = inspection.recommended_backend;
    selectedTargetExe = toRelativeExe(inspection.target_exe_path, inspection.game_folder_path);
    installerDiscoveredExes = [];
    installerMessage = '';
    launchArgs = '';
    customEnvText = '';
    showAdvanced = false;
  });

  const allExeOptions = $derived(() => {
    const set = new Set<string>();
    if (selectedTargetExe) set.add(selectedTargetExe);
    set.add(toRelativeExe(inspection.target_exe_path, inspection.game_folder_path));
    for (const c of inspection.exe_candidates) {
      set.add(toRelativeExe(c, inspection.game_folder_path));
    }
    for (const d of installerDiscoveredExes) {
      set.add(d);
    }
    return Array.from(set);
  });

  const advancedSummary = $derived(
    [
      enableRetina ? `Retina ${dpi} DPI` : `${dpi} DPI`,
      copyFiles ? 'Standalone' : 'Symlink',
      enableMsync ? 'MSYNC' : 'Standard sync'
    ].join(' · ')
  );

  const needsInstallerFirst = $derived(
    inspection.is_installer && installerDiscoveredExes.length === 0
  );

  const actionsDisabled = $derived(
    isPacking || inspection.is_anticheat_blocked || needsInstallerFirst
  );

  async function handleRunInstaller() {
    isRunningInstaller = true;
    installerMessage = 'Running setup wizard in Wine...';
    try {
      const slug =
        (appName.trim() || inspection.app_display_name)
          .toLowerCase()
          .replace(/[^a-z0-9]+/g, '-')
          .replace(/^-+|-+$/g, '') || 'app';
      const discovered = await runInstallerInPrefix(inspection.target_exe_path, slug);
      installerDiscoveredExes = discovered;
      if (discovered.length > 0) {
        selectedTargetExe = discovered[0];
        installerMessage = `Installed. Selected ${discovered[0]}`;
      } else {
        installerMessage = 'Installer finished. Verify the target executable below.';
      }
    } catch (err: unknown) {
      installerMessage = err instanceof Error ? err.message : String(err);
    } finally {
      isRunningInstaller = false;
    }
  }

  function handleStartPackaging() {
    const envObj = parseEnvLines(customEnvText);
    onPack({
      appName: appName.trim() || inspection.app_display_name,
      targetExe:
        selectedTargetExe || toRelativeExe(inspection.target_exe_path, inspection.game_folder_path),
      backend: selectedBackend,
      enableMsync,
      copyFiles,
      launchArgs: launchArgs.trim() || undefined,
      customEnv: Object.keys(envObj).length > 0 ? envObj : undefined,
      enableRetina,
      dpi
    });
  }
</script>

<div class="w-full flex flex-col space-y-3.5 pb-4">
  <!-- Compact Top Navigation & Metadata -->
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button
      type="button"
      onclick={onBack}
      disabled={isPacking}
      class="inline-flex items-center gap-1.5 min-h-[34px] px-2.5 py-1 rounded-lg text-xs font-medium text-zinc-300 hover:text-zinc-100 hover:bg-white/[0.06] transition-colors disabled:opacity-50"
    >
      <ArrowLeft class="w-3.5 h-3.5" aria-hidden="true" />
      <span>Back</span>
    </button>

    <div class="flex items-center gap-2 text-[11px] text-zinc-300">
      <span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#161618] border border-white/[0.08]">
        <Gamepad2 class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
        <span>{inspection.detected_engine}</span>
      </span>
      <span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#161618] border border-white/[0.08]">
        <Cpu class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
        <span>{inspection.is_64bit ? '64-bit' : '32-bit'}</span>
      </span>
    </div>
  </div>

  <!-- Installer / Setup Wizard Banner -->
  {#if inspection.is_installer}
    <div class="rounded-xl px-4 py-3 bg-[#18181b] border border-amber-500/35 flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-start gap-2.5 min-w-0 flex-1">
        <AlertTriangle class="w-4 h-4 text-amber-400 shrink-0 mt-0.5" aria-hidden="true" />
        <div class="space-y-0.5 min-w-0">
          <div class="text-xs font-semibold text-amber-200">Setup installer detected</div>
          <p class="text-[11px] text-zinc-300 leading-relaxed">
            {installerMessage || 'Run the setup wizard first so Swifter can find the installed app executable.'}
          </p>
        </div>
      </div>

      <button
        type="button"
        onclick={handleRunInstaller}
        disabled={isRunningInstaller}
        class="inline-flex items-center gap-1.5 min-h-[36px] px-3.5 py-1.5 rounded-lg bg-zinc-100 hover:bg-white text-zinc-950 font-semibold text-xs transition-colors disabled:opacity-50 shrink-0"
      >
        {#if isRunningInstaller}
          <div class="w-3.5 h-3.5 border-2 border-zinc-900 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
          <span>Running...</span>
        {:else}
          <Play class="w-3.5 h-3.5" aria-hidden="true" />
          <span>Run Setup Wizard</span>
        {/if}
      </button>
    </div>
  {/if}

  <!-- Anti-Cheat Warning Banner -->
  {#if inspection.is_anticheat_blocked}
    <div class="rounded-xl px-4 py-3 bg-[#18181b] border border-rose-500/40 flex items-start gap-2.5 text-rose-200">
      <ShieldAlert class="w-4 h-4 text-rose-400 shrink-0 mt-0.5" aria-hidden="true" />
      <div class="space-y-0.5">
        <div class="text-xs font-semibold text-rose-200">Kernel anti-cheat detected</div>
        <p class="text-[11px] text-rose-200/85 leading-relaxed">
          {inspection.anticheat_reason || 'This app uses a Windows kernel anti-cheat driver that cannot run under Wine on macOS.'}
        </p>
      </div>
    </div>
  {/if}

  <!-- Unified Configuration Panel -->
  <div class="rounded-xl border border-white/[0.08] bg-[#161618] divide-y divide-white/[0.06] overflow-hidden">
    <!-- App Identity & Executable -->
    <div class="p-4 flex flex-col sm:flex-row items-start gap-4">
      <div class="w-16 h-16 rounded-xl bg-[#111113] border border-white/[0.08] flex items-center justify-center shrink-0 overflow-hidden p-1.5">
        {#if inspection.icon_data_url}
          <img
            src={inspection.icon_data_url}
            alt={appName || inspection.app_display_name}
            width="64"
            height="64"
            class="w-full h-full object-contain rounded-lg"
          />
        {:else}
          <AppWindow class="w-7 h-7 text-zinc-400" aria-hidden="true" />
        {/if}
      </div>

      <div class="flex-1 w-full min-w-0 space-y-2.5">
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div>
            <label for="app-name-input" class="flex items-center gap-1.5 text-xs font-medium text-zinc-300 mb-1">
              <AppWindow class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              <span>App Name</span>
            </label>
            <input
              id="app-name-input"
              type="text"
              bind:value={appName}
              class="w-full h-9 px-3 rounded-lg glass-input text-xs font-medium text-zinc-100"
              placeholder="e.g. My Application"
            />
          </div>

          <div>
            <label for="target-exe-select" class="flex items-center gap-1.5 text-xs font-medium text-zinc-300 mb-1">
              <FileCode2 class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              <span>Target Executable</span>
            </label>
            {#if allExeOptions().length > 1}
              <div class="relative">
                <select
                  id="target-exe-select"
                  bind:value={selectedTargetExe}
                  class="w-full h-9 pl-3 pr-8 rounded-lg glass-input text-xs font-mono text-zinc-200 appearance-none"
                >
                  {#each allExeOptions() as opt}
                    <option value={opt} class="bg-zinc-900 text-zinc-100">{opt}</option>
                  {/each}
                </select>
                <ChevronDown
                  class="w-3.5 h-3.5 text-zinc-400 pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2"
                  aria-hidden="true"
                />
              </div>
            {:else}
              <input
                id="target-exe-select"
                type="text"
                bind:value={selectedTargetExe}
                class="w-full h-9 px-3 rounded-lg glass-input text-xs font-mono text-zinc-200"
              />
            {/if}
          </div>
        </div>

        <div class="flex items-center gap-1.5 text-[11px] text-zinc-400 min-w-0">
          <Folder class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
          <span class="font-mono truncate" title={inspection.game_folder_path}>
            {inspection.game_folder_path}
          </span>
        </div>
      </div>
    </div>

    <!-- Graphics Engine Selection -->
    <div class="p-4 space-y-2.5">
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 text-xs font-semibold text-zinc-200">
          <Layers class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Graphics Engine</span>
        </div>
        {#if selectedBackend === 'D3DMetal' && !hasD3DMetal}
          <span class="inline-flex items-center gap-1 text-[11px] text-amber-300">
            <AlertTriangle class="w-3 h-3" aria-hidden="true" />
            <span>GPTK not detected</span>
          </span>
        {/if}
      </div>

      <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
        {#each backendOptions as option}
          {@const BackendIcon = option.icon}
          {@const isSelected = selectedBackend === option.id}
          {@const isRecommended = inspection.recommended_backend === option.id}
          <label
            class="relative flex items-start gap-2.5 p-3 rounded-lg border transition-colors cursor-pointer
              {isSelected
                ? 'border-zinc-300 bg-white/[0.08] text-zinc-100'
                : 'border-white/[0.07] hover:border-white/[0.15] bg-[#111113]/60 text-zinc-300'}"
          >
            <input
              type="radio"
              name="backend"
              value={option.id}
              bind:group={selectedBackend}
              class="sr-only"
            />
            <BackendIcon
              class="w-4 h-4 shrink-0 mt-0.5 {isSelected ? 'text-zinc-100' : 'text-zinc-400'}"
              aria-hidden="true"
            />
            <div class="min-w-0 flex-1">
              <div class="flex items-center justify-between gap-1.5">
                <span class="text-xs font-semibold text-zinc-100 truncate">{option.label}</span>
                {#if isRecommended}
                  <span class="px-1.5 py-0.5 text-[10px] rounded bg-white/[0.09] text-zinc-200 font-medium shrink-0">
                    Recommended
                  </span>
                {:else if option.id === 'D3DMetal' && !hasD3DMetal}
                  <span class="px-1.5 py-0.5 text-[10px] rounded bg-amber-500/15 text-amber-300 font-medium shrink-0">
                    Needs GPTK
                  </span>
                {/if}
              </div>
              <div class="text-[11px] text-zinc-400 mt-0.5">{option.subtitle}</div>
            </div>
          </label>
        {/each}
      </div>

      {#if selectedBackend === 'D3DMetal' && !hasD3DMetal}
        <p class="text-[11px] text-amber-300/90 leading-relaxed">
          Apple D3DMetal was not found in the current Wine runtime. Choose DXVK unless you have a GPTK runtime installed.
        </p>
      {/if}
    </div>

    <!-- Collapsible Advanced Options -->
    <div>
      <button
        type="button"
        aria-expanded={showAdvanced}
        onclick={() => (showAdvanced = !showAdvanced)}
        class="w-full px-4 py-2.5 flex items-center justify-between gap-3 text-left hover:bg-white/[0.03] transition-colors"
      >
        <span class="inline-flex items-center gap-2 text-xs font-medium text-zinc-200">
          <SlidersHorizontal class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Advanced Options</span>
        </span>
        <span class="inline-flex items-center gap-2 min-w-0">
          <span class="text-[11px] text-zinc-400 truncate hidden sm:inline">
            {advancedSummary}
          </span>
          <ChevronDown
            class="w-3.5 h-3.5 text-zinc-400 transition-transform duration-150 shrink-0 {showAdvanced ? 'rotate-180' : ''}"
            aria-hidden="true"
          />
        </span>
      </button>

      {#if showAdvanced}
        <div class="px-4 pb-4 pt-2 border-t border-white/[0.06] space-y-3.5 bg-[#121215]">
          <!-- Toggles: MSYNC, Standalone Copy, Retina -->
          <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
            <label class="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#18181c] border border-white/[0.07] hover:border-white/[0.14] transition-colors cursor-pointer">
              <span class="inline-flex items-center gap-2 min-w-0">
                <Gauge class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
                <span class="min-w-0">
                  <span class="block text-xs font-medium text-zinc-200 truncate">MSYNC / ESYNC</span>
                  <span class="block text-[10px] text-zinc-400 truncate">Lower frame latency</span>
                </span>
              </span>
              <input type="checkbox" bind:checked={enableMsync} class="w-4 h-4 rounded accent-zinc-300 shrink-0" />
            </label>

            <label class="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#18181c] border border-white/[0.07] hover:border-white/[0.14] transition-colors cursor-pointer">
              <span class="inline-flex items-center gap-2 min-w-0">
                <HardDrive class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
                <span class="min-w-0">
                  <span class="block text-xs font-medium text-zinc-200 truncate">Standalone App</span>
                  <span class="block text-[10px] text-zinc-400 truncate">
                    {copyFiles ? 'Copy files into .app' : 'Symlink source folder'}
                  </span>
                </span>
              </span>
              <input type="checkbox" bind:checked={copyFiles} class="w-4 h-4 rounded accent-zinc-300 shrink-0" />
            </label>

            <label class="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#18181c] border border-white/[0.07] hover:border-white/[0.14] transition-colors cursor-pointer">
              <span class="inline-flex items-center gap-2 min-w-0">
                <Monitor class="w-3.5 h-3.5 text-zinc-400 shrink-0" aria-hidden="true" />
                <span class="min-w-0">
                  <span class="block text-xs font-medium text-zinc-200 truncate">Retina 2x Mode</span>
                  <span class="block text-[10px] text-zinc-400 truncate">Crisp HiDPI rendering</span>
                </span>
              </span>
              <input type="checkbox" bind:checked={enableRetina} class="w-4 h-4 rounded accent-zinc-300 shrink-0" />
            </label>
          </div>

          <!-- Windows DPI Scale -->
          <div class="space-y-1.5">
            <div class="flex items-center justify-between text-xs">
              <span class="inline-flex items-center gap-1.5 font-medium text-zinc-300">
                <Monitor class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                <span>Windows UI Scale</span>
              </span>
              <span class="text-[11px] font-mono text-zinc-400">{dpi} DPI</span>
            </div>
            <div class="grid grid-cols-4 gap-2">
              {#each dpiOptions as opt}
                <button
                  type="button"
                  onclick={() => (dpi = opt.value)}
                  class="py-1.5 px-2 rounded-lg border text-center transition-colors
                    {dpi === opt.value
                      ? 'border-zinc-300 bg-white/[0.09] text-zinc-100'
                      : 'border-white/[0.07] hover:border-white/[0.15] bg-[#18181c] text-zinc-300'}"
                >
                  <span class="block text-xs font-semibold">{opt.label}</span>
                  <span class="block text-[10px] font-mono text-zinc-400">{opt.detail}</span>
                </button>
              {/each}
            </div>
          </div>

          <!-- Launch Args & DXVK Overlay -->
          <div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <div class="sm:col-span-2">
              <label for="launch-args-input" class="flex items-center gap-1.5 text-xs font-medium text-zinc-300 mb-1">
                <Terminal class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                <span>Launch Arguments</span>
              </label>
              <input
                id="launch-args-input"
                type="text"
                bind:value={launchArgs}
                class="w-full h-9 px-3 rounded-lg glass-input text-xs font-mono text-zinc-100"
                placeholder="e.g. -novid -windowed"
              />
            </div>

            <div>
              <label for="dxvk-hud-select" class="flex items-center gap-1.5 text-xs font-medium text-zinc-300 mb-1">
                <Activity class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
                <span>DXVK Overlay</span>
              </label>
              <div class="relative">
                <select
                  id="dxvk-hud-select"
                  value={getDxvkHudMode(customEnvText)}
                  onchange={(e) => (customEnvText = setDxvkHudMode(customEnvText, e.currentTarget.value))}
                  class="w-full h-9 pl-3 pr-8 rounded-lg glass-input text-xs text-zinc-200 appearance-none"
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

          <!-- Environment Variables -->
          <div>
            <label for="custom-env-input" class="flex items-center gap-1.5 text-xs font-medium text-zinc-300 mb-1">
              <Terminal class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
              <span>Environment Variables</span>
            </label>
            <textarea
              id="custom-env-input"
              bind:value={customEnvText}
              rows={2}
              class="w-full p-2.5 rounded-lg glass-input text-xs font-mono text-zinc-100 resize-y"
              placeholder="KEY=VALUE (one per line)"
            ></textarea>
          </div>
        </div>
      {/if}
    </div>
  </div>

  <!-- Action Footer -->
  <div class="flex items-center justify-end gap-2.5">
    <button
      type="button"
      onclick={() =>
        onTestRun(
          resolveDryRunExePath(selectedTargetExe),
          selectedBackend,
          launchArgs.trim() || undefined,
          parseEnvLines(customEnvText)
        )}
      disabled={isDryRunning || actionsDisabled}
      class="inline-flex items-center gap-2 min-h-[38px] px-4 py-2 rounded-xl border border-white/[0.1] bg-[#1b1b1f] hover:bg-[#232329] disabled:opacity-40 text-xs font-medium text-zinc-200 transition-colors"
    >
      {#if isDryRunning}
        <div class="w-3.5 h-3.5 border-2 border-zinc-300 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
        <span>Testing...</span>
      {:else if needsInstallerFirst}
        <Lock class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
        <span>Install First</span>
      {:else}
        <Play class="w-3.5 h-3.5 text-zinc-300" aria-hidden="true" />
        <span>Test Run (3s)</span>
      {/if}
    </button>

    <button
      type="button"
      onclick={handleStartPackaging}
      disabled={actionsDisabled}
      class="inline-flex items-center gap-2 min-h-[38px] px-5 py-2 rounded-xl bg-zinc-100 hover:bg-white disabled:opacity-40 text-xs font-semibold text-zinc-950 transition-colors shadow-sm"
    >
      {#if isPacking}
        <div class="w-3.5 h-3.5 border-2 border-zinc-900 border-t-transparent rounded-full animate-spin" aria-hidden="true"></div>
        <span>Packaging...</span>
      {:else if needsInstallerFirst}
        <Lock class="w-3.5 h-3.5 text-zinc-700" aria-hidden="true" />
        <span>Run Setup First</span>
      {:else}
        <Package class="w-3.5 h-3.5" aria-hidden="true" />
        <span>Pack App</span>
      {/if}
    </button>
  </div>
</div>
