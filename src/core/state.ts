import type { ProjectItem, Status } from './types';

export function setStatus(it: ProjectItem, status: Status): ProjectItem {
  return { ...it, status };
}

/** Update collected amount: any progress means "collecting", reaching the total means "done". */
export function setCollected(it: ProjectItem, value: number): ProjectItem {
  if (!Number.isFinite(value) || value < 0) return it;
  const collected = Math.floor(value);
  const status: Status = collected >= it.total ? 'done' : collected > 0 || it.status === 'done' ? 'collecting' : it.status;
  return { ...it, collected, status };
}

export const progress = (it: ProjectItem) => Math.min(1, it.total ? it.collected / it.total : 0);
export const missingQty = (it: ProjectItem) => Math.max(0, it.total - it.collected);
