<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { page } from "$app/stores";
  import { feedSubscriptions, refreshSubscriptionsTrigger } from "$lib/stores";

  interface Subscription {
    id: string;
    sortOrder: number;
    url: string;
    title: string;
    link: string | null;
    description: string | null;
    lastRead: number | null;
    lastItemPublished: number | null;
  }

  let tabsContainerEl = $state<HTMLDivElement | null>(null);

  async function loadSubscriptions() {
    try {
      const subs = await invoke<Subscription[]>("get_subscriptions");
      feedSubscriptions.set(subs);
    } catch {
      feedSubscriptions.set([]);
    }
  }

  function getTabLabel(sub: Subscription): string {
    if (sub.title?.trim()) return sub.title;
    try {
      return new URL(sub.url).hostname;
    } catch {
      return sub.url;
    }
  }

  $effect(() => {
    const _trigger = $refreshSubscriptionsTrigger;
    loadSubscriptions();
  });

  $effect(() => {
    const id = $page.params.id;
    if (tabsContainerEl && id) {
      const tab = tabsContainerEl.querySelector(`[data-feed-tab="${id}"]`);
      tab?.scrollIntoView({ block: "nearest", inline: "center", behavior: "smooth" });
    }
  });
</script>

<div class="min-h-screen bg-neutral-100 dark:bg-neutral-900 text-neutral-900 dark:text-neutral-100">
  <div class="max-w-4xl mx-auto p-6">
    {#if $feedSubscriptions.length > 0}
      <div
        bind:this={tabsContainerEl}
        class="flex overflow-x-auto gap-0 -mx-6 px-6 pb-4 mb-4 border-b border-neutral-200 dark:border-neutral-700"
        role="tablist"
      >
        {#each $feedSubscriptions as sub (sub.id)}
          <a
            data-feed-tab={sub.id}
            href="/feed/{sub.id}"
            role="tab"
            aria-selected={$page.params.id === sub.id}
            class="flex-shrink-0 px-4 py-2 rounded-t text-sm font-medium whitespace-nowrap transition-colors {$page.params.id === sub.id
              ? 'bg-neutral-200 dark:bg-neutral-700 text-neutral-900 dark:text-neutral-100'
              : 'text-neutral-600 dark:text-neutral-400 hover:bg-neutral-200/50 dark:hover:bg-neutral-700/50 hover:text-neutral-900 dark:hover:text-neutral-100'}"
          >
            {getTabLabel(sub)}
          </a>
        {/each}
      </div>
    {/if}
    <slot />
  </div>
</div>
