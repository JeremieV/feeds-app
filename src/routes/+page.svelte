<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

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
  let addUrl = $state("");
  let addSubmitting = $state(false);
  let addError = $state<string | null>(null);
  let fetchLoadingId = $state<string | null>(null);
  let deleteLoadingId = $state<string | null>(null);
  let remoteUrl = $state("");
  let remoteAuthToken = $state("");
  let remoteSaving = $state(false);
  let remoteOpen = $state(false);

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

  async function handleAddFeed(e: Event) {
    e.preventDefault();
    if (!addUrl.trim()) return;
    addSubmitting = true;
    addError = null;
    try {
      const sub = await invoke<Subscription>("add_feed", {
        url: addUrl.trim(),
      });
      addUrl = "";
      await loadSubscriptions();
      // Fetch feed to populate title (and items) from the URL
      fetchLoadingId = sub.id;
      try {
        await invoke("fetch_feed", { subscriptionId: sub.id });
        await loadSubscriptions();
      } catch {
        // Non-fatal: feed was added, title may stay empty
      } finally {
        fetchLoadingId = null;
      }
    } catch (e) {
      addError = String(e);
    } finally {
      addSubmitting = false;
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

  async function handleFetch(subscriptionId: string) {
    fetchLoadingId = subscriptionId;
    try {
      await invoke("fetch_feed", { subscriptionId });
      await loadSubscriptions();
    } catch (e) {
      error = String(e);
    } finally {
      fetchLoadingId = null;
    }
  }

  async function loadRemoteConfig() {
    try {
      const cfg = await invoke<{ url: string | null; authToken: string | null }>("get_remote_config");
      remoteUrl = cfg.url ?? "";
      remoteAuthToken = cfg.authToken ?? "";
    } catch {
      remoteUrl = "";
      remoteAuthToken = "";
    }
  }

  async function saveRemoteConfig(e: Event) {
    e.preventDefault();
    remoteSaving = true;
    try {
      await invoke("set_remote_config", { url: remoteUrl.trim(), authToken: remoteAuthToken.trim() });
    } catch (e) {
      addError = String(e);
    } finally {
      remoteSaving = false;
    }
  }

  $effect(() => {
    loadSubscriptions();
  });
</script>

<main class="min-h-screen bg-neutral-100 dark:bg-neutral-900 text-neutral-900 dark:text-neutral-100 p-6">
  <div class="max-w-4xl mx-auto">
    <h1 class="text-2xl font-semibold mb-6">Feeds</h1>

    <!-- Add feed form -->
    <form
      class="mb-8 p-4 bg-white dark:bg-neutral-800 rounded-lg shadow border border-neutral-200 dark:border-neutral-700"
      onsubmit={handleAddFeed}
    >
      <h2 class="text-lg font-medium mb-3">Add feed</h2>
      <div class="flex flex-wrap gap-3 items-end">
        <label class="flex-1 min-w-[200px]">
          <span class="block text-sm text-neutral-600 dark:text-neutral-400 mb-1">URL</span>
          <input
            type="url"
            class="w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-700 px-3 py-2"
            placeholder="https://..."
            bind:value={addUrl}
            required
          />
        </label>
        <button
          type="submit"
          class="rounded bg-blue-600 text-white px-4 py-2 hover:bg-blue-700 disabled:opacity-50"
          disabled={addSubmitting}
        >
          {addSubmitting ? "Adding…" : "Add"}
        </button>
      </div>
      {#if addError}
        <p class="mt-2 text-sm text-red-600 dark:text-red-400">{addError}</p>
      {/if}
    </form>

    <!-- Remote database -->
    <section class="mb-8">
      <button
        type="button"
        class="text-lg font-medium text-neutral-700 dark:text-neutral-300 hover:underline"
        onclick={() => { remoteOpen = !remoteOpen; if (remoteOpen) loadRemoteConfig(); }}
      >
        {remoteOpen ? "▼" : "▶"} Remote database
      </button>
      {#if remoteOpen}
        <form
          class="mt-3 p-4 bg-white dark:bg-neutral-800 rounded-lg shadow border border-neutral-200 dark:border-neutral-700"
          onsubmit={saveRemoteConfig}
        >
          <label class="block mb-2">
            <span class="block text-sm text-neutral-600 dark:text-neutral-400 mb-1">Turso database URL</span>
            <input
              type="url"
              class="w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-700 px-3 py-2"
              placeholder="https://..."
              bind:value={remoteUrl}
            />
          </label>
          <label class="block mb-3">
            <span class="block text-sm text-neutral-600 dark:text-neutral-400 mb-1">Auth token</span>
            <input
              type="password"
              class="w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-700 px-3 py-2"
              placeholder="Token"
              bind:value={remoteAuthToken}
            />
          </label>
          <button
            type="submit"
            class="rounded bg-blue-600 text-white px-4 py-2 hover:bg-blue-700 disabled:opacity-50"
            disabled={remoteSaving}
          >
            {remoteSaving ? "Saving…" : "Save"}
          </button>
        </form>
      {/if}
    </section>

    {#if loading}
      <p class="text-neutral-500">Loading subscriptions…</p>
    {:else if error}
      <p class="text-red-600 dark:text-red-400">{error}</p>
    {:else if subscriptions.length === 0}
      <p class="text-neutral-500">No feeds yet. Add one above.</p>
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
                  class="rounded bg-neutral-200 dark:bg-neutral-600 text-neutral-800 dark:text-neutral-200 px-3 py-1.5 text-sm hover:bg-neutral-300 dark:hover:bg-neutral-500 disabled:opacity-50"
                  onclick={() => handleFetch(sub.id)}
                  disabled={fetchLoadingId === sub.id}
                >
                  {fetchLoadingId === sub.id ? "Fetching…" : "Fetch"}
                </button>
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
</main>
