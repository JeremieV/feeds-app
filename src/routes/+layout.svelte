<script lang="ts">
  import "../app.css";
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

  let showAddFeedModal = $state(false);
  let showRemoteModal = $state(false);
  let addFeedUrl = $state("");
  let addFeedSubmitting = $state(false);
  let addFeedError = $state<string | null>(null);
  let refreshAllLoading = $state(false);
  let remoteUrl = $state("");
  let remoteAuthToken = $state("");
  let remoteSaving = $state(false);
  let remoteSignedIn = $state(false);

  async function loadRemoteStatus() {
    try {
      const cfg = await invoke<{ url: string | null; authToken: string | null }>("get_remote_config");
      remoteSignedIn = !!(cfg.url && cfg.authToken);
    } catch {
      remoteSignedIn = false;
    }
  }

  async function openAddFeedModal() {
    addFeedUrl = "";
    addFeedError = null;
    showAddFeedModal = true;
  }

  async function closeAddFeedModal() {
    showAddFeedModal = false;
  }

  async function handleAddFeedSubmit(e: Event) {
    e.preventDefault();
    if (!addFeedUrl.trim()) return;
    addFeedSubmitting = true;
    addFeedError = null;
    try {
      const sub = await invoke<Subscription>("add_feed", { url: addFeedUrl.trim() });
      closeAddFeedModal();
      try {
        await invoke("fetch_feed", { subscriptionId: sub.id });
      } catch {
        // non-fatal
      }
      refreshSubscriptionsTrigger.update((n) => n + 1);
    } catch (err) {
      addFeedError = String(err);
    } finally {
      addFeedSubmitting = false;
    }
  }

  async function refreshAllFeeds() {
    refreshAllLoading = true;
    try {
      if (remoteSignedIn) {
        try {
          await invoke("sync_subscriptions");
        } catch {
          // ignore sync errors
        }
      }
      const subs = await invoke<Subscription[]>("get_subscriptions");
      for (const sub of subs) {
        try {
          await invoke("fetch_feed", { subscriptionId: sub.id });
        } catch {
          // continue with next
        }
      }
      refreshSubscriptionsTrigger.update((n) => n + 1);
    } catch {
      // ignore
    } finally {
      refreshAllLoading = false;
    }
  }

  async function openRemoteModal() {
    showRemoteModal = true;
    await loadRemoteForm();
  }

  async function loadRemoteForm() {
    try {
      const cfg = await invoke<{ url: string | null; authToken: string | null }>("get_remote_config");
      remoteUrl = cfg.url ?? "";
      remoteAuthToken = cfg.authToken ?? "";
    } catch {
      remoteUrl = "";
      remoteAuthToken = "";
    }
  }

  function closeRemoteModal() {
    showRemoteModal = false;
  }

  async function saveRemoteConfig(e: Event) {
    e.preventDefault();
    remoteSaving = true;
    try {
      await invoke("set_remote_config", { url: remoteUrl.trim(), authToken: remoteAuthToken.trim() });
      remoteSignedIn = !!(remoteUrl.trim() && remoteAuthToken.trim());
      closeRemoteModal();
    } catch {
      // could show error
    } finally {
      remoteSaving = false;
    }
  }

  async function signOut() {
    try {
      await invoke("set_remote_config", { url: "", authToken: "" });
      remoteSignedIn = false;
      closeRemoteModal();
    } catch {
      remoteSignedIn = false;
    }
  }

  $effect(() => {
    loadRemoteStatus();
  });
</script>

<div class="h-screen flex flex-col overflow-hidden bg-neutral-100 dark:bg-neutral-900 text-neutral-900 dark:text-neutral-100">
  <nav class="shrink-0 py-3 bg-white dark:bg-neutral-800 border-b border-neutral-200 dark:border-neutral-700">
    <div class="max-w-4xl mx-auto px-6 flex items-center justify-between">
      <a href="/" class="font-semibold text-lg text-neutral-900 dark:text-neutral-100 hover:underline">Feeds</a>
      <div class="flex items-center gap-3">
        <button
          type="button"
          class="rounded px-3 py-1.5 text-sm bg-neutral-200 dark:bg-neutral-600 hover:bg-neutral-300 dark:hover:bg-neutral-500 disabled:opacity-50"
          onclick={refreshAllFeeds}
          disabled={refreshAllLoading}
        >
          {refreshAllLoading ? "Refreshing…" : "Refresh"}
        </button>
        <button
          type="button"
          class="rounded px-3 py-1.5 text-sm bg-blue-600 text-white hover:bg-blue-700"
          onclick={openAddFeedModal}
        >
          Add feed
        </button>
        <button
          type="button"
          class="rounded px-3 py-1.5 text-sm border border-neutral-300 dark:border-neutral-600 hover:bg-neutral-100 dark:hover:bg-neutral-700"
          onclick={() => remoteSignedIn ? signOut() : openRemoteModal()}
        >
          {remoteSignedIn ? "Sign out" : "Sign in"}
        </button>
      </div>
    </div>
  </nav>

  <main class="flex-1 min-h-0 overflow-auto">
    <slot />
  </main>
</div>

<!-- Add feed modal -->
{#if showAddFeedModal}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
    role="dialog"
    aria-modal="true"
    aria-labelledby="add-feed-title"
  >
    <div
      class="bg-white dark:bg-neutral-800 rounded-lg shadow-xl border border-neutral-200 dark:border-neutral-700 p-6 w-full max-w-md mx-4"
      onclick={(e) => e.stopPropagation()}
    >
      <h2 id="add-feed-title" class="text-lg font-semibold mb-4">Add feed</h2>
      <form onsubmit={handleAddFeedSubmit}>
        <label class="block mb-3">
          <span class="block text-sm text-neutral-600 dark:text-neutral-400 mb-1">URL</span>
          <input
            type="url"
            class="w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-700 px-3 py-2"
            placeholder="https://..."
            bind:value={addFeedUrl}
            required
          />
        </label>
        {#if addFeedError}
          <p class="text-sm text-red-600 dark:text-red-400 mb-3">{addFeedError}</p>
        {/if}
        <div class="flex gap-2 justify-end">
          <button
            type="button"
            class="rounded border border-neutral-300 dark:border-neutral-600 px-4 py-2 hover:bg-neutral-100 dark:hover:bg-neutral-700"
            onclick={closeAddFeedModal}
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded bg-blue-600 text-white px-4 py-2 hover:bg-blue-700 disabled:opacity-50"
            disabled={addFeedSubmitting}
          >
            {addFeedSubmitting ? "Adding…" : "Add"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

<!-- Remote DB (sign in) modal -->
{#if showRemoteModal}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
    role="dialog"
    aria-modal="true"
    aria-labelledby="remote-db-title"
  >
    <div
      class="bg-white dark:bg-neutral-800 rounded-lg shadow-xl border border-neutral-200 dark:border-neutral-700 p-6 w-full max-w-md mx-4"
      onclick={(e) => e.stopPropagation()}
    >
      <h2 id="remote-db-title" class="text-lg font-semibold mb-4">Sign in to remote database</h2>
      <form onsubmit={saveRemoteConfig}>
        <label class="block mb-3">
          <span class="block text-sm text-neutral-600 dark:text-neutral-400 mb-1">Turso database URL</span>
          <input
            type="url"
            class="w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-700 px-3 py-2"
            placeholder="https://..."
            bind:value={remoteUrl}
          />
        </label>
        <label class="block mb-4">
          <span class="block text-sm text-neutral-600 dark:text-neutral-400 mb-1">Auth token</span>
          <input
            type="password"
            class="w-full rounded border border-neutral-300 dark:border-neutral-600 bg-white dark:bg-neutral-700 px-3 py-2"
            placeholder="Token"
            bind:value={remoteAuthToken}
          />
        </label>
        <div class="flex gap-2 justify-end">
          <button
            type="button"
            class="rounded border border-neutral-300 dark:border-neutral-600 px-4 py-2 hover:bg-neutral-100 dark:hover:bg-neutral-700"
            onclick={closeRemoteModal}
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded bg-blue-600 text-white px-4 py-2 hover:bg-blue-700 disabled:opacity-50"
            disabled={remoteSaving}
          >
            {remoteSaving ? "Saving…" : "Sign in"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
