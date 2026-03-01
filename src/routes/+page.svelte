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
  let draggingId = $state<string | null>(null);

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

  function handleDragStart(e: DragEvent, id: string) {
    draggingId = id;
    e.dataTransfer?.setData("text/plain", id);
    e.dataTransfer!.effectAllowed = "move";
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
  }

  function handleDragEnd() {
    draggingId = null;
  }

  async function handleDrop(e: DragEvent, dropTargetId: string) {
    e.preventDefault();
    const draggedId = e.dataTransfer?.getData("text/plain");
    if (!draggedId || draggedId === dropTargetId) return;
    const fromIdx = subscriptions.findIndex((s) => s.id === draggedId);
    const toIdx = subscriptions.findIndex((s) => s.id === dropTargetId);
    if (fromIdx === -1 || toIdx === -1) return;
    const reordered = [...subscriptions];
    const [removed] = reordered.splice(fromIdx, 1);
    reordered.splice(toIdx, 0, removed);
    subscriptions = reordered;
    try {
      await invoke("reorder_subscriptions", { orderedIds: reordered.map((s) => s.id) });
      refreshSubscriptionsTrigger.update((n) => n + 1);
    } catch {
      subscriptions = await invoke("get_subscriptions");
    }
  }

  function handleDragOver(e: DragEvent) {
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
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
      <ul class="space-y-2">
        {#each subscriptions as sub (sub.id)}
          <li
            class="flex items-center justify-between gap-3 rounded px-2 py-1 -mx-2 {draggingId === sub.id
              ? 'opacity-50'
              : ''}"
            draggable="true"
            data-subscription-id={sub.id}
            ondragstart={(e) => handleDragStart(e, sub.id)}
            ondragend={handleDragEnd}
            ondragover={handleDragOver}
            ondrop={(e) => handleDrop(e, sub.id)}
          >
            <span
              class="shrink-0 cursor-grab active:cursor-grabbing text-neutral-400 dark:text-neutral-500 select-none touch-none"
              aria-hidden="true"
              title="Drag to reorder"
            >⋮⋮</span>
            <div class="min-w-0 flex-1">
              <a
                href="/feed/{sub.id}"
                class="font-medium text-blue-600 dark:text-blue-400 hover:underline truncate block"
                onclick={(e) => e.stopPropagation()}
              >
                {sub.title || sub.url}
              </a>
              <p class="text-sm text-neutral-500 dark:text-neutral-400 truncate">{sub.url}</p>
            </div>
            <button
              type="button"
              class="rounded bg-red-100 dark:bg-red-900/40 text-red-700 dark:text-red-300 px-3 py-1.5 text-sm hover:bg-red-200 dark:hover:bg-red-900/60 disabled:opacity-50 shrink-0"
              onclick={() => handleDelete(sub.id)}
              disabled={deleteLoadingId === sub.id}
            >
              {deleteLoadingId === sub.id ? "Deleting…" : "Delete"}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>
