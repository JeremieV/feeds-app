<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { refreshSubscriptionsTrigger } from "$lib/stores";

  interface Subscription {
    id: string;
    sortOrder: number;
    url: string;
    title: string;
    lastRead: number | null;
    lastItemPublished: number | null;
  }

  let subscriptions = $state<Subscription[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let deleteLoadingId = $state<string | null>(null);

  async function loadSubscriptions() {
    loading = true;
    error = null;
    try {
      subscriptions = await invoke("get_subscriptions");
    } catch (e) {
      error = String(e);
      subscriptions = [];
    } finally {
      loading = false;
    }
  }

  function formatTs(ms: number | null): string {
    if (ms == null) return "Never";
    try {
      return new Date(ms).toLocaleString();
    } catch {
      return "Never";
    }
  }

  async function handleDelete(subscriptionId: string) {
    deleteLoadingId = subscriptionId;
    try {
      await invoke("delete_subscription", { id: subscriptionId });
      await loadSubscriptions();
    } catch (e) {
      error = String(e);
    } finally {
      deleteLoadingId = null;
    }
  }

  $effect(() => {
    $refreshSubscriptionsTrigger;
    loadSubscriptions();
  });
</script>

<div class="p-6">
  <div class="max-w-4xl mx-auto">
    {#if loading}
      <p class="text-neutral-500">Loading subscriptions…</p>
    {:else if error}
      <p class="text-red-600 dark:text-red-400">{error}</p>
    {:else if subscriptions.length === 0}
      <p class="text-neutral-500">No feeds yet. Use the Add feed button above to add one.</p>
    {:else}
      <ul class="space-y-3">
        {#each subscriptions as sub (sub.id)}
          <li
            class="p-4 bg-white dark:bg-neutral-800 rounded-lg shadow border border-neutral-200 dark:border-neutral-700"
          >
            <div class="flex flex-wrap items-center gap-2 justify-between">
              <div class="min-w-0 flex-1">
                <a
                  href="/feed/{sub.id}"
                  class="font-medium text-blue-600 dark:text-blue-400 hover:underline truncate block"
                >
                  {sub.title || sub.url}
                </a>
                <p class="text-sm text-neutral-500 dark:text-neutral-400 truncate">{sub.url}</p>
                <p class="text-xs text-neutral-400 dark:text-neutral-500 mt-1">
                  Last read: {formatTs(sub.lastRead)} · Last item: {formatTs(sub.lastItemPublished)}
                </p>
              </div>
              <div class="flex gap-2 shrink-0">
                <button
                  type="button"
                  class="rounded bg-red-100 dark:bg-red-900/40 text-red-700 dark:text-red-300 px-3 py-1.5 text-sm hover:bg-red-200 dark:hover:bg-red-900/60 disabled:opacity-50"
                  onclick={() => handleDelete(sub.id)}
                  disabled={deleteLoadingId === sub.id}
                >
                  {deleteLoadingId === sub.id ? "Deleting…" : "Delete"}
                </button>
              </div>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>
