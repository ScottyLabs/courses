<script lang="ts">
  let { label, min, max, step, lower, upper, onlower, onupper }: {
    label: string; min: number; max: number; step: number; lower: number; upper: number;
    onlower: (value: string) => void; onupper: (value: string) => void;
  } = $props();
  const start = $derived((lower - min) / (max - min) * 100);
  const end = $derived((upper - min) / (max - min) * 100);
</script>

<div class="filter-range">
  <div class="range-track" style:--start={`${start}%`} style:--end={`${end}%`}>
    <input aria-label={`Minimum ${label}`} aria-valuetext={`${lower} ${label}`} type="range" {min} {max} {step} value={lower}
      oninput={event => onlower(String(Math.min(Number(event.currentTarget.value), upper)))} />
    <input aria-label={`Maximum ${label}`} aria-valuetext={`${upper} ${label}`} type="range" {min} {max} {step} value={upper}
      oninput={event => onupper(String(Math.max(Number(event.currentTarget.value), lower)))} />
  </div>
  <output aria-label={`Selected ${label} range`}>{lower}-{upper}</output>
</div>

<style>
  .filter-range { display: flex; align-items: center; gap: 12px; margin-top: 12px; font-size: 14px; line-height: 20px; }
  .range-track { position: relative; flex: 1; min-width: 0; height: 20px; }
  .range-track::before { content: ''; position: absolute; inset: 9px 6px auto; height: 2px; background: linear-gradient(to right, var(--color-fg-light-gray) var(--start), #0d9dce var(--start) var(--end), var(--color-fg-light-gray) var(--end)); }
  input { position: absolute; inset: 0; width: 100%; height: 20px; margin: 0; padding: 0; appearance: none; background: transparent; pointer-events: none; }
  input::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px; border: 0; border-radius: 50%; background: #0d9dce; cursor: pointer; pointer-events: auto; }
  input::-moz-range-thumb { width: 12px; height: 12px; border: 0; border-radius: 50%; background: #0d9dce; cursor: pointer; pointer-events: auto; }
  input:focus-visible { outline: 2px solid #0d89be; outline-offset: 3px; border-radius: 6px; }
  input:focus-visible::-webkit-slider-thumb { box-shadow: 0 0 0 4px #0d89be26; }
  output { min-width: 44px; font-weight: 600; text-align: right; font-variant-numeric: tabular-nums; }
</style>
