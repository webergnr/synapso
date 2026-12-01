// /llms.txt: the agent reference as plain Markdown (the llms.txt convention).
// The same file /llm renders, so the two cannot drift.
import type { APIRoute } from 'astro';
import text from '../content/llm.md?raw';

export const GET: APIRoute = () =>
  new Response(text, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
