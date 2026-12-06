import type { AccountMenuState } from "@editor-core/components/shared/quickNav/useAccountMenuState";

export type { AccountMenuState };

/** Offline PufferFish PDF build: never expose sign-in actions. */
export function useAccountMenuState(): AccountMenuState {
  return { actions: [] };
}
