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

  let subscriptionId = $derived($page.params.id);
  let items = $state<FeedItem[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let fetchLoading = $state(false);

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

  async function handleFetch() {
    if (!subscriptionId) return;
    fetchLoading = true;
    try {
      await invoke("fetch_feed", { subscriptionId });
      await loadItems();
    } catch (e) {
      error = String(e);
    } finally {
      fetchLoading = false;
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

  $effect(() => {
    subscriptionId = $page.params.id;
    if (subscriptionId) loadItems();
  });
</script>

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
      <button
        type="button"
        class="mt-2 rounded bg-blue-600 text-white px-4 py-2 hover:bg-blue-700"
        onclick={handleFetch}
      >
        Fetch feed
      </button>
    {:else if items.length === 0}
      <p class="text-neutral-500 mb-4">No items yet. Fetch the feed to load entries.</p>
      <button
        type="button"
        class="rounded bg-blue-600 text-white px-4 py-2 hover:bg-blue-700 disabled:opacity-50"
        onclick={handleFetch}
        disabled={fetchLoading}
      >
        {fetchLoading ? "Fetching…" : "Fetch feed"}
      </button>
    {:else}
      <div class="flex items-center justify-between mb-4">
        <h1 class="text-xl font-semibold">Feed items</h1>
        <button
          type="button"
          class="rounded bg-neutral-200 dark:bg-neutral-600 px-3 py-1.5 text-sm hover:bg-neutral-300 dark:hover:bg-neutral-500 disabled:opacity-50"
          onclick={handleFetch}
          disabled={fetchLoading}
        >
          {fetchLoading ? "Fetching…" : "Refresh"}
        </button>
      </div>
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
