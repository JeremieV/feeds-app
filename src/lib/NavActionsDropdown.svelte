<script lang="ts">
  import { getContext } from "svelte";

  type NavActions = {
    refreshAllFeeds: () => Promise<void>;
    openAddFeedModal: () => void;
    remoteSignedIn: boolean;
    signOut: () => void;
    openRemoteModal: () => void;
    refreshAllLoading: boolean;
  };

  const actions = getContext<NavActions>("navActions");
  /** When true, menu opens above the trigger (e.g. when tab bar is at bottom). */
  let { openAbove = false }: { openAbove?: boolean } = $props();
  let open = $state(false);
  let triggerEl = $state<HTMLButtonElement | null>(null);

  function handleClickOutside(e: MouseEvent) {
    if (open && triggerEl && !triggerEl.contains(e.target as Node)) {
      const target = e.target as HTMLElement;
      if (!target.closest("[data-nav-actions-menu]")) {
        open = false;
      }
    }
  }

  $effect(() => {
    if (typeof window === "undefined") return;
    if (open) {
      window.addEventListener("click", handleClickOutside);
      return () => window.removeEventListener("click", handleClickOutside);
    }
  });
</script>

{#if actions}
  <div class="relative shrink-0" data-nav-actions-menu>
    <button
      bind:this={triggerEl}
      type="button"
      class="rounded p-2 text-neutral-600 dark:text-neutral-400 hover:bg-neutral-200 dark:hover:bg-neutral-600 hover:text-neutral-900 dark:hover:text-neutral-100"
      onclick={() => (open = !open)}
      aria-haspopup="true"
      aria-expanded={open}
    >
      <span class="sr-only">Actions</span>
      <span aria-hidden="true">⋮</span>
    </button>
    {#if open}
      <div
        class="absolute right-0 z-50 min-w-[10rem] rounded border border-neutral-200 dark:border-neutral-600 bg-white dark:bg-neutral-800 py-1 shadow-lg {openAbove
          ? 'bottom-full mb-1'
          : 'top-full mt-1'}"
        role="menu"
      >
        <button
          type="button"
          role="menuitem"
          class="w-full px-4 py-2 text-left text-sm hover:bg-neutral-100 dark:hover:bg-neutral-700 disabled:opacity-50"
          disabled={actions.refreshAllLoading}
          onclick={() => {
            actions.refreshAllFeeds();
            open = false;
          }}
        >
          {actions.refreshAllLoading ? "Refreshing…" : "Refresh all feeds"}
        </button>
        <button
          type="button"
          role="menuitem"
          class="w-full px-4 py-2 text-left text-sm hover:bg-neutral-100 dark:hover:bg-neutral-700"
          onclick={() => {
            actions.openAddFeedModal();
            open = false;
          }}
        >
          Add feed
        </button>
        <button
          type="button"
          role="menuitem"
          class="w-full px-4 py-2 text-left text-sm hover:bg-neutral-100 dark:hover:bg-neutral-700"
          onclick={() => {
            actions.remoteSignedIn ? actions.signOut() : actions.openRemoteModal();
            open = false;
          }}
        >
          {actions.remoteSignedIn ? "Sign out" : "Sign in"}
        </button>
      </div>
    {/if}
  </div>
{/if}
