<script lang="ts">
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { Blocks, ExternalLink, GitBranch, Scale, User } from 'lucide-svelte';
  import { APP_VERSION } from '$lib/version';

  const credits = [
    {
      name: 'WineHQ & Gcenx',
      who: 'Dean M. & WineHQ',
      role: 'Windows compatibility layer and official macOS binary builds',
      url: 'https://github.com/Gcenx/macOS_Wine_builds'
    },
    {
      name: 'DXVK',
      who: 'Philip Rebohle',
      role: 'DirectX 9-11 to Vulkan translation layer',
      url: 'https://github.com/doitsujin/dxvk'
    },
    {
      name: 'MoltenVK',
      who: 'The Khronos Group',
      role: 'Vulkan graphics and compute driver over Apple Metal',
      url: 'https://github.com/KhronosGroup/MoltenVK'
    },
    {
      name: 'WineMetalGL',
      who: 'MetalSharp',
      role: 'OpenGL 1.0-4.6 to Apple Metal translation layer',
      url: 'https://github.com/MetalSharp/WineMetalGL'
    },
    {
      name: 'Tauri',
      who: 'Tauri Apps',
      role: 'Lightweight desktop harness and native OS bridge',
      url: 'https://github.com/tauri-apps/tauri'
    },
    {
      name: 'Rust',
      who: 'Rust Foundation',
      role: 'Packaging engine, prefix manager, and PE binary analyzer',
      url: 'https://www.rust-lang.org'
    },
    {
      name: 'Svelte 5',
      who: 'Rich Harris & Contributors',
      role: 'Reactive frontend framework and UI state management',
      url: 'https://github.com/sveltejs/svelte'
    },
    {
      name: 'Tailwind CSS',
      who: 'Tailwind Labs',
      role: 'Utility-first styling for the desktop interface',
      url: 'https://tailwindcss.com'
    }
  ] as const;

  async function openLink(url: string) {
    try {
      await openUrl(url);
    } catch {
      window.open(url, '_blank');
    }
  }
</script>

<div class="w-full flex flex-col space-y-4 pb-6 text-zinc-300">
  <!-- App Identity Card -->
  <section class="rounded-xl p-5 border border-white/[0.08] bg-[#161618] flex flex-col sm:flex-row items-center sm:items-start text-center sm:text-left gap-4">
    <img
      src="/logo-swifter.png"
      alt="Swifter"
      width="56"
      height="56"
      class="w-14 h-14 rounded-xl object-contain shrink-0"
    />

    <div class="flex-1 min-w-0 space-y-2">
      <div class="flex flex-col sm:flex-row sm:items-baseline gap-1.5">
        <h2 class="text-base font-bold text-zinc-100">Swifter</h2>
        <span class="text-xs font-mono text-zinc-400">v{APP_VERSION}</span>
      </div>

      <p class="text-xs text-zinc-400 leading-relaxed">
        macOS utility that packages Windows executables (.exe) and game folders into native, self-contained .app bundles with isolated micro-prefixes.
      </p>

      <div class="pt-1 flex flex-wrap items-center justify-center sm:justify-start gap-2">
        <button
          type="button"
          onclick={() => openLink('https://github.com/msandypr')}
          class="inline-flex items-center gap-1.5 min-h-[32px] px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] border border-white/[0.09] text-xs font-medium text-zinc-200 transition-colors"
        >
          <User class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>msandypr</span>
          <ExternalLink class="w-3 h-3 text-zinc-400" aria-hidden="true" />
        </button>

        <button
          type="button"
          onclick={() => openLink('https://github.com/msandypr/swifter')}
          class="inline-flex items-center gap-1.5 min-h-[32px] px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] border border-white/[0.09] text-xs font-medium text-zinc-200 transition-colors"
        >
          <GitBranch class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>Source Code</span>
          <ExternalLink class="w-3 h-3 text-zinc-400" aria-hidden="true" />
        </button>

        <button
          type="button"
          onclick={() => openLink('https://github.com/msandypr/swifter/blob/master/LICENSE')}
          class="inline-flex items-center gap-1.5 min-h-[32px] px-2.5 py-1 rounded-lg bg-[#1d1d22] hover:bg-[#25252b] border border-white/[0.09] text-xs font-medium text-zinc-200 transition-colors"
        >
          <Scale class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
          <span>GPL-3.0</span>
          <ExternalLink class="w-3 h-3 text-zinc-400" aria-hidden="true" />
        </button>
      </div>
    </div>
  </section>

  <!-- Open-Source Credits -->
  <section class="rounded-xl border border-white/[0.08] bg-[#161618] overflow-hidden">
    <div class="px-4 py-2.5 border-b border-white/[0.06] flex items-center gap-2">
      <Blocks class="w-3.5 h-3.5 text-zinc-400" aria-hidden="true" />
      <h3 class="text-xs font-semibold text-zinc-200">Open-Source Credits</h3>
    </div>

    <div class="divide-y divide-white/[0.06]">
      {#each credits as credit}
        <div class="flex items-center justify-between px-4 py-2.5 gap-3">
          <div class="min-w-0 space-y-0.5">
            <div class="flex items-center gap-2 text-xs">
              <span class="font-medium text-zinc-100">{credit.name}</span>
              <span class="text-zinc-400 font-mono text-[11px] truncate">by {credit.who}</span>
            </div>
            <p class="text-[11px] text-zinc-400 leading-relaxed truncate">{credit.role}</p>
          </div>
          <button
            type="button"
            onclick={() => openLink(credit.url)}
            aria-label="Visit {credit.name}"
            title="Visit {credit.name}"
            class="p-1.5 rounded-lg text-zinc-400 hover:text-zinc-100 hover:bg-white/[0.06] transition-colors shrink-0"
          >
            <ExternalLink class="w-3.5 h-3.5" aria-hidden="true" />
          </button>
        </div>
      {/each}
    </div>
  </section>
</div>
