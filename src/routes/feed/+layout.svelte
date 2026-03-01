<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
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

  async function loadSubscriptions() {
    try {
      const subs = await invoke<Subscription[]>("get_subscriptions");
      feedSubscriptions.set(subs);
    } catch {
      feedSubscriptions.set([]);
    }
  }

  $effect(() => {
    const _trigger = $refreshSubscriptionsTrigger;
    loadSubscriptions();
  });
</script>

<div class="min-h-screen bg-neutral-100 dark:bg-neutral-900 text-neutral-900 dark:text-neutral-100">
  <slot />
</div>
