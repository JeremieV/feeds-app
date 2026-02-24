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
    link: string | null;
    description: string | null;
    lastRead: number | null;
    lastItemPublished: number | null;
  }

  let subscriptionId = $derived($page.params.id);
  let subscription = $state<Subscription | null>(null);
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

  async function loadSubscription() {
    if (!subscriptionId) return;
    try {
      const sub = await invoke<Subscription | null>("get_subscription", { id: subscriptionId });
      subscription = sub;
    } catch {
      subscription = null;
    }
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

  function itemDomainIfExternal(itemLink: string): string | null {
    if (!subscription?.url) return null;
    const feedDomain = getDomain(subscription.url);
    const itemDomain = getDomain(itemLink);
    if (!feedDomain || !itemDomain) return null;
    if (itemDomain === feedDomain) return null;
    return itemDomain.replace(/^www\./, '');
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
      loadSubscription();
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
    {#if !subscriptionId}
      <p class="text-neutral-500">No feed selected.</p>
    {:else if loading}
      <p class="text-neutral-500">Loading…</p>
    {:else}
      {#if subscription}
        <header class="mb-6 space-y-1">
          {#if subscription.title}
            <h1 class="text-xl font-semibold">{subscription.title}</h1>
          {/if}
          {#if subscription.link}
            <p class="text-sm">
              <a
                href={subscription.link}
                target="_blank"
                rel="noopener noreferrer"
                class="text-blue-600 dark:text-blue-400 hover:underline break-all"
              >
                {subscription.link}
              </a>
            </p>
          {/if}
          <p class="text-sm text-neutral-500 dark:text-neutral-400">
            <a
              href={subscription.url}
              target="_blank"
              rel="noopener noreferrer"
              class="text-blue-600 dark:text-blue-400 hover:underline break-all"
            >
              {subscription.url}
            </a>
          </p>
          {#if subscription.description}
            <p class="text-sm text-neutral-600 dark:text-neutral-400 mt-2">{subscription.description}</p>
          {/if}
        </header>
      {/if}
      {#if error}
        <p class="text-red-600 dark:text-red-400">{error}</p>
      {:else if items.length === 0}
        <p class="text-neutral-500">No items yet. Use Refresh all feeds in the navbar to load entries.</p>
      {:else}
      <ul class="space-y-1">
        {#each items as item (item.id)}
          <li class="py-1">
            <button
              type="button"
              class="inline-flex flex-wrap items-baseline gap-x-2 group text-left"
              onclick={() => item.link && openLink(item.link)}
            >
              <span class="font-medium text-blue-600 dark:text-blue-400 group-hover:underline">
                {item.title || "(no title)"}
              </span>
              {#if itemDomainIfExternal(item.link)}
                <span class="text-neutral-400 dark:text-neutral-500">
                  ({itemDomainIfExternal(item.link)})
                </span>
              {/if}
            </button>
            {#if item.publishedAt}
              <p class="text-sm text-neutral-500 dark:text-neutral-400 mt-0.5">
                {formatDate(item.publishedAt)}
              </p>
            {/if}
          </li>
        {/each}
      </ul>
      {/if}
    {/if}
  </div>
</main>
