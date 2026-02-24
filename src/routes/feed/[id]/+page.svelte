<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { page } from "$app/stores";
  import { goto } from "$app/navigation";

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
    lastRead: number | null;
    lastItemPublished: number | null;
  }

  let subscriptionId = $derived($page.params.id);
  let items = $state<FeedItem[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let subscriptionIds = $state<string[]>([]);

  async function loadSubscriptionsOrder() {
    try {
      const subs = await invoke<Subscription[]>("get_subscriptions");
      subscriptionIds = subs.map((s) => s.id);
    } catch {
      subscriptionIds = [];
    }
  }

  function getPrevNext(): { prev: string | null; next: string | null } {
    const idx = subscriptionIds.indexOf(subscriptionId ?? "");
    if (idx === -1) return { prev: null, next: null };
    return {
      prev: idx > 0 ? subscriptionIds[idx - 1] : null,
      next: idx >= 0 && idx < subscriptionIds.length - 1 ? subscriptionIds[idx + 1] : null,
    };
  }

  async function loadItems() {
    if (!subscriptionId) return;
    loading = true;
    error = null;
    try {
      items = await invoke("get_feed_items", { subscriptionId });
    } catch (e) {
      error = String(e);
      items = [];
    } finally {
      loading = false;
    }
  }

  function formatDate(ms: number | null): string {
    if (ms == null) return "";
    try {
      return new Date(ms).toLocaleString();
    } catch {
      return "";
    }
  }

  async function openLink(url: string) {
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url);
    } catch {
      window.open(url, "_blank");
    }
  }

  function goPrev() {
    const { prev } = getPrevNext();
    if (prev) goto(`/feed/${prev}`);
  }

  function goNext() {
    const { next } = getPrevNext();
    if (next) goto(`/feed/${next}`);
  }

  function handleKeydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement;
    if (target.closest("input") || target.closest("textarea") || target.closest("[contenteditable]")) return;
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      goPrev();
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      goNext();
    }
  }

  let touchStartX = 0;
  const SWIPE_THRESHOLD = 80;

  function handleTouchStart(e: TouchEvent) {
    touchStartX = e.touches[0]?.clientX ?? 0;
  }

  function handleTouchEnd(e: TouchEvent) {
    const endX = e.changedTouches[0]?.clientX ?? 0;
    const deltaX = touchStartX - endX;
    if (Math.abs(deltaX) > SWIPE_THRESHOLD) {
      if (deltaX > 0) goNext();
      else goPrev();
    }
  }

  let wheelAccum = 0;
  const WHEEL_THRESHOLD = 100;

  function handleWheel(e: WheelEvent) {
    if (Math.abs(e.deltaX) < Math.abs(e.deltaY)) return;
    wheelAccum += e.deltaX;
    if (wheelAccum >= WHEEL_THRESHOLD) {
      wheelAccum = 0;
      goNext();
    } else if (wheelAccum <= -WHEEL_THRESHOLD) {
      wheelAccum = 0;
      goPrev();
    }
  }

  $effect(() => {
    subscriptionId = $page.params.id;
    if (subscriptionId) {
      loadItems();
      loadSubscriptionsOrder();
    }
  });
</script>

<svelte:window
  onkeydown={handleKeydown}
  ontouchstart={handleTouchStart}
  ontouchend={handleTouchEnd}
  onwheel={handleWheel}
/>

<main class="min-h-screen bg-neutral-100 dark:bg-neutral-900 text-neutral-900 dark:text-neutral-100 p-6">
  <div class="max-w-4xl mx-auto">
    <a
      href="/"
      class="inline-block text-blue-600 dark:text-blue-400 hover:underline mb-6"
    >
      ← Back to feeds
    </a>

    {#if !subscriptionId}
      <p class="text-neutral-500">No feed selected.</p>
    {:else if loading}
      <p class="text-neutral-500">Loading feed items…</p>
    {:else if error}
      <p class="text-red-600 dark:text-red-400">{error}</p>
    {:else if items.length === 0}
      <p class="text-neutral-500">No items yet. Use Refresh all feeds in the navbar to load entries.</p>
    {:else}
      <h1 class="text-xl font-semibold mb-4">Feed items</h1>
      <ul class="space-y-3">
        {#each items as item (item.id)}
          <li
            class="p-4 bg-white dark:bg-neutral-800 rounded-lg shadow border border-neutral-200 dark:border-neutral-700"
          >
            <button
              type="button"
              class="text-left w-full group"
              onclick={() => item.link && openLink(item.link)}
            >
              <span class="font-medium text-blue-600 dark:text-blue-400 group-hover:underline block">
                {item.title || "(no title)"}
              </span>
              {#if item.publishedAt}
                <span class="text-sm text-neutral-500 dark:text-neutral-400">
                  {formatDate(item.publishedAt)}
                </span>
              {/if}
              {#if item.content}
                <p class="mt-1 text-sm text-neutral-600 dark:text-neutral-400 line-clamp-2">
                  {item.content.replace(/<[^>]+>/g, "").slice(0, 200)}
                  {item.content.length > 200 ? "…" : ""}
                </p>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</main>
