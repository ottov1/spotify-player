<script lang="ts">
  // Volume button; opens a vertical slider above it. Closes on outside click or Escape.
  import { api } from "../lib/api";
  import { player } from "../lib/player.svelte";
  import Icon from "./Icon.svelte";

  let open = $state(false);
  let root = $state<HTMLElement>();

  // While dragging, show the drag value instead of the last one Soloist reported.
  let dragging = $state<number | null>(null);
  const shown = $derived(dragging ?? player.state.volume);

  function commit() {
    if (dragging === null) return;
    api.setVolume(dragging);
    dragging = null;
  }

  function onPointerdown(e: PointerEvent) {
    if (!open || !(e.target instanceof Node) || root?.contains(e.target)) return;
    open = false;
  }

  function onKeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") open = false;
  }
</script>

<svelte:window onpointerdown={onPointerdown} onkeydown={onKeydown} />

<div class="volume" bind:this={root}>
  {#if open}
    <div class="popover">
      <span class="pct">{shown}</span>
      <input
        type="range"
        min="0"
        max="100"
        value={shown}
        style="--pct: {shown}%"
        aria-label="Volume"
        oninput={(e) => (dragging = Number(e.currentTarget.value))}
        onchange={commit}
      />
    </div>
  {/if}

  <button class="toggle" class:open title="Volume {shown}%" onclick={() => (open = !open)}>
    <Icon name="volume" size={18} />
  </button>
</div>

<style>
  .volume {
    position: relative;
    display: flex;
    justify-content: flex-end;
  }

  .toggle {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    color: var(--text-2);
  }

  .toggle:hover,
  .toggle.open {
    color: var(--text);
    background: var(--hover);
  }

  .popover {
    position: absolute;
    bottom: calc(100% + 10px);
    right: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    width: 32px;
    padding: 10px 0 14px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.18);
  }

  .pct {
    font-size: 11px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }

  /* Vertical slim slider, filled from the bottom up to --pct. */
  input[type="range"] {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 4px;
    height: 120px;
    appearance: none;
    border-radius: 2px;
    background: linear-gradient(to top, var(--accent) var(--pct), var(--border) var(--pct));
  }

  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--text);
  }
</style>
