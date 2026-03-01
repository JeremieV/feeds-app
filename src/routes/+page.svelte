<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { feedSubscriptions } from "$lib/stores";
  import NavActionsDropdown from "$lib/NavActionsDropdown.svelte";

  interface FeedItem {
    id: string;
    subscriptionId: string;
    title: string;
    link: string;
    publishedAt: number | null;
    content: string | null;
    fetchedAt: number;
  }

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

  let itemsByFeedId = $state<Record<string, FeedItem[]>>({});
  let loading = $state(true);
  let scrollContainerEl = $state<HTMLDivElement | null>(null);
  let activeFeedId = $state<string | null>(null);

  $effect(() => {
    const subs = $feedSubscriptions;
    if (subs.length > 0 && !loading && activeFeedId === null) {
      activeFeedId = subs[0].id;
    }
  });

  function getTabLabel(sub: Subscription): string {
    if (sub.title?.trim()) return sub.title;
    try {
      return new URL(sub.url).hostname;
    } catch {
      return sub.url;
    }
  }

  async function loadAllItems() {
    const subs = $feedSubscriptions;
    if (subs.length === 0) {
      itemsByFeedId = {};
      loading = false;
      return;
    }
    loading = true;
    try {
      const results = await Promise.all(
        subs.map((s) => invoke<FeedItem[]>("get_feed_items", { subscriptionId: s.id }))
      );
      const byId: Record<string, FeedItem[]> = {};
      subs.forEach((s, i) => {
        byId[s.id] = results[i] ?? [];
      });
      itemsByFeedId = byId;
    } catch {
      itemsByFeedId = {};
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const subs = $feedSubscriptions;
    loadAllItems();
  });

  function scrollToFeed(id: string) {
    const el = document.getElementById(id);
    el?.scrollIntoView({ behavior: "smooth", inline: "start", block: "start" });
  }

  function formatDate(ms: number | null): string {
    if (ms == null) return "";
    try {
      const d = new Date(ms);
      const now = new Date();
      if (
        d.getFullYear() === now.getFullYear() &&
        d.getMonth() === now.getMonth() &&
        d.getDate() === now.getDate()
      ) {
        return "Today";
      }
      if (d.getFullYear() === now.getFullYear()) {
        return d.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
      }
      return String(d.getFullYear());
    } catch {
      return "";
    }
  }

  function getDomain(url: string): string | null {
    try {
      return new URL(url).hostname;
    } catch {
      return null;
    }
  }

  function itemDomainIfExternal(feedUrl: string, itemLink: string): string | null {
    const feedDomain = getDomain(feedUrl);
    const itemDomain = getDomain(itemLink);
    if (!feedDomain || !itemDomain) return null;
    if (itemDomain === feedDomain) return null;
    return itemDomain.replace(/^www\./, "");
  }

  async function openLink(url: string) {
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url);
    } catch {
      window.open(url, "_blank");
    }
  }

  $effect(() => {
    const container = scrollContainerEl;
    const subs = $feedSubscriptions;
    const isReady = !loading && subs.length > 0;
    if (!container || !isReady) return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) {
            const id = (e.target as HTMLElement).id;
            if (id) activeFeedId = id;
          }
        }
      },
      { root: container, threshold: 0.5 }
    );
    subs.forEach((s) => {
      const el = document.getElementById(s.id);
      if (el) observer.observe(el);
    });
    return () => observer.disconnect();
  });

  let hasScrolledToHash = false;
  $effect(() => {
    if (typeof window === "undefined" || hasScrolledToHash) return;
    const hash = window.location.hash.slice(1);
    if (!hash || loading) return;
    const subs = $feedSubscriptions;
    if (subs.some((s) => s.id === hash)) {
      hasScrolledToHash = true;
      setTimeout(() => scrollToFeed(hash), 150);
    }
  });
</script>

<svelte:head>
  <style>
    .snap-x-mandatory {
      scroll-snap-type: x mandatory;
      -webkit-overflow-scrolling: touch;
    }
    .snap-start {
      scroll-snap-align: start;
      scroll-snap-stop: always;
    }
  </style>
</svelte:head>

<div class="flex flex-col h-full min-h-0 bg-neutral-100 dark:bg-neutral-900 text-neutral-900 dark:text-neutral-100">
  {#if $feedSubscriptions.length > 0}
    <div
      class="flex items-center gap-0 shrink-0 border-b border-neutral-200 dark:border-neutral-700"
      role="tablist"
    >
      <div class="flex overflow-x-auto gap-0 flex-1 min-w-0 px-4">
        {#each $feedSubscriptions as sub (sub.id)}
          <button
            type="button"
            role="tab"
            aria-selected={activeFeedId === sub.id}
            class="flex-shrink-0 px-4 py-2 rounded-t text-sm font-medium whitespace-nowrap transition-colors {activeFeedId === sub.id
              ? "bg-neutral-200 dark:bg-neutral-700 text-neutral-900 dark:text-neutral-100"
              : "text-neutral-600 dark:text-neutral-400 hover:bg-neutral-200/50 dark:hover:bg-neutral-700/50 hover:text-neutral-900 dark:hover:text-neutral-100"}"
            onclick={() => scrollToFeed(sub.id)}
          >
            {getTabLabel(sub)}
          </button>
        {/each}
      </div>
      <NavActionsDropdown />
    </div>
  {:else}
    <div class="flex items-center shrink-0 border-b border-neutral-200 dark:border-neutral-700 px-4 py-2">
      <NavActionsDropdown />
    </div>
  {/if}

  {#if $feedSubscriptions.length === 0}
    <div class="p-6 text-neutral-500 flex-1 min-h-0 overflow-auto">No feeds yet. Use the dropdown to add one.</div>
  {:else if loading}
    <div class="p-6 text-neutral-500 flex-1 min-h-0 overflow-auto">Loading…</div>
  {:else}
    <div
      bind:this={scrollContainerEl}
      class="flex overflow-x-auto overflow-y-hidden flex-1 min-h-0 m-4 gap-4 snap-x-mandatory"
    >
      {#each $feedSubscriptions as sub (sub.id)}
        <section
          id={sub.id}
          class="snap-start flex-shrink-0 w-full h-full min-w-full"
        >
          <div class="rounded-2xl border border-neutral-200 dark:border-neutral-700 overflow-hidden h-full bg-white dark:bg-neutral-800 flex flex-col min-h-0">
            <div class="p-6 overflow-y-auto flex-1 min-h-0">
              {#if (itemsByFeedId[sub.id] ?? []).length === 0}
                <p class="text-neutral-500">No items yet. Use Refresh in the dropdown to load entries.</p>
              {:else}
                <ul class="space-y-1">
                  {#each itemsByFeedId[sub.id] ?? [] as item (item.id)}
                    <li class="py-1">
                      <a
                        href={item.link || "#"}
                        target="_blank"
                        rel="noopener noreferrer"
                        class="inline-flex flex-wrap items-baseline gap-x-2 group text-left"
                        onclick={(e) => {
                          e.preventDefault();
                          if (item.link) openLink(item.link);
                        }}
                      >
                        <span class="font-medium text-blue-600 dark:text-blue-400 group-hover:underline">
                          {item.title || "(no title)"}
                        </span>
                        {#if itemDomainIfExternal(sub.url, item.link)}
                          <span class="text-neutral-400 dark:text-neutral-500">
                            ({itemDomainIfExternal(sub.url, item.link)})
                          </span>
                        {/if}
                      </a>
                      {#if item.publishedAt}
                        <p class="text-sm text-neutral-500 dark:text-neutral-400 mt-0.5">
                          {formatDate(item.publishedAt)}
                        </p>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>
