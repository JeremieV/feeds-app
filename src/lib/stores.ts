import { writable } from "svelte/store";

/** Bump this to tell the feeds page to reload subscriptions (e.g. after add feed or refresh all). */
export const refreshSubscriptionsTrigger = writable(0);

/** Cached subscription list for the feed tab bar so it persists across in-page navigations. */
export const feedSubscriptions = writable<{
  id: string;
  sortOrder: number;
  url: string;
  title: string;
  link: string | null;
  description: string | null;
  lastRead: number | null;
  lastItemPublished: number | null;
}[]>([]);
