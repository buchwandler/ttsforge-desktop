<script lang="ts">
  import type { EngineOption, JsonValue } from "../lib/types";

  export let enabled = false;
  export let options: EngineOption[] = [];
  export let values: Record<string, JsonValue> = {};
  export let onChange: (value: Record<string, JsonValue>) => void;

  function optionValue(option: EngineOption): JsonValue {
    return (values[option.name] ?? option.default) as JsonValue;
  }

  function updateOption(option: EngineOption, value: string): void {
    let parsed: JsonValue = value;
    if (option.value_type === "boolean") parsed = value === "true";
    else if (option.value_type === "number" || option.value_type === "integer") parsed = value === "" ? null : Number(value);
    else if (option.choices.length) {
      try { parsed = JSON.parse(value) as JsonValue; } catch { parsed = value; }
    }
    onChange({ ...values, [option.name]: parsed });
  }
</script>

{#if options.length}
  <details class="engine-options">
    <summary>Engine options ({options.length})</summary>
    <div class="form-grid">
      {#each options as option (option.name)}
        <label>
          <span>{option.name}{option.required ? " *" : ""}</span>
          {#if option.choices.length}
            <select value={JSON.stringify(optionValue(option))} disabled={!enabled} onchange={(event) => updateOption(option, event.currentTarget.value)}>
              {#each option.choices as choice (JSON.stringify(choice))}
                <option value={JSON.stringify(choice)}>{String(choice)}</option>
              {/each}
            </select>
          {:else if option.value_type === "boolean"}
            <input type="checkbox" checked={Boolean(optionValue(option))} disabled={!enabled} onchange={(event) => updateOption(option, String(event.currentTarget.checked))} />
          {:else if option.value_type === "number" || option.value_type === "integer"}
            <input type="number" value={String(optionValue(option) ?? "")} min={option.minimum ?? undefined} max={option.maximum ?? undefined} disabled={!enabled} onchange={(event) => updateOption(option, event.currentTarget.value)} />
          {:else}
            <input value={String(optionValue(option) ?? "")} disabled={!enabled} onchange={(event) => updateOption(option, event.currentTarget.value)} />
          {/if}
          <small class="muted">{option.description}</small>
        </label>
      {/each}
    </div>
  </details>
{/if}

<style>
  .engine-options { margin-top: 1rem; }
  summary { cursor: pointer; font-weight: 650; }
</style>
