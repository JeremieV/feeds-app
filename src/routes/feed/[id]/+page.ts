import { redirect } from "@sveltejs/kit";

export const prerender = false;

export function load({ params }: { params: { id: string } }) {
  redirect(302, "/feed#" + params.id);
}
