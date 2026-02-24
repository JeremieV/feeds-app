import { writable } from "svelte/store";

/** Bump this to tell the feeds page to reload subscriptions (e.g. after add feed or refresh all). */
export const refreshSubscriptionsTrigger = writable(0);
