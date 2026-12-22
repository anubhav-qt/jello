<!-- The agent panel's Memory page (docs/design.md#chats-caching-and-memory):
     the skills Jello measured from practice, ten dots each with a trend,
     then the agent's notes about the player by kind, each with Forget, and
     the switch that makes the agent ask before saving one. -->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { mayChangeMemory, NOTE_KINDS, type MemoryNote, type MemoryView, type SkillView, type SongSkillView } from "./agent";

  let view: MemoryView | null = $state(null);
  let problem = $state("");

  const AREA_WORDS: Record<string, string> = {
    technique: "Technique",
    rhythm: "Rhythm",
    harmony: "Harmony",
    ear: "Ear",
    improvising: "Improvising",
    pieces: "Pieces",
    writing: "Writing",
  };

  const TREND_WORDS: Record<string, string> = {
    up: "going up",
    down: "going down",
    steady: "steady",
    new: "new",
  };

  const DOTS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

  async function load() {
    try {
      view = await invoke<MemoryView>("memory_view");
      problem = "";
    } catch (error) {
      problem = String(error);
    }
  }

  async function forget(note: MemoryNote) {
    try {
      await invoke("forget_memory", { id: note.id });
    } catch (error) {
      problem = String(error);
    }
  }

  async function switchAskFirst() {
    if (view === null) {
      return;
    }
    try {
      await invoke("set_memory_ask_first", { askFirst: !view.ask_first });
    } catch (error) {
      problem = String(error);
    }
  }

  function notesOf(kind: string): MemoryNote[] {
    if (view === null) {
      return [];
    }
    return view.notes.filter((note) => note.kind === kind);
  }

  function skillWords(skill: SkillView): string {
    if (!skill.measured) {
      return "not measured yet";
    }
    if (skill.tries === undefined || skill.tries === 0) {
      return "no tries yet";
    }
    let tries = `${skill.tries} tries`;
    if (skill.tries === 1) {
      tries = "1 try";
    }
    let trend = "";
    if (skill.trend !== null && skill.trend !== undefined) {
      trend = `, ${TREND_WORDS[skill.trend]}`;
    }
    return `${tries}${trend}`;
  }

  // A song skill's area, tries and where it was last met, like
  // "Rhythm · 3 tries · Verse bar 2 of Racing Riff".
  function songSkillWords(skill: SongSkillView): string {
    const area = AREA_WORDS[skill.area] ?? skill.area;
    let words = `${area} · ${skillWords(skill)}`;
    if (skill.from !== null) {
      words = `${words} · ${skill.from.section} bar ${skill.from.bar} of ${skill.from.song}`;
    }
    return words;
  }

  function level(skill: SkillView): number {
    if (skill.level === null || skill.level === undefined) {
      return 0;
    }
    return skill.level;
  }

  onMount(() => {
    load();
    const stops = [
      listen("memory-changed", () => load()),
      listen<{ tool: string }>("agent-acted", (event) => {
        if (mayChangeMemory(event.payload.tool)) {
          load();
        }
      }),
      listen("practice-try", () => load()),
    ];
    return () => {
      for (const stop of stops) {
        stop.then((unlisten) => unlisten());
      }
    };
  });
</script>

<div class="agent-memory">
  {#if problem !== ""}
    <p class="agent-error">{problem}</p>
  {/if}
  {#if view === null}
    <div class="agent-waiting" data-tip="Memory"><Icon name="memory" size="26px" /></div>
  {:else}
    {#each view.skills as skill (skill.area)}
      <div class="agent-skill" class:is-unmeasured={!skill.measured} data-tip={skillWords(skill)}>
        <span class="agent-skill-name">{AREA_WORDS[skill.area] ?? skill.area}</span>
        <span class="agent-skill-dots" aria-label="{level(skill)} of 10">
          {#each DOTS as dot (dot)}
            <span class:is-on={dot <= level(skill)}></span>
          {/each}
        </span>
      </div>
    {/each}
    {#if (view.song_skills ?? []).length > 0}
      <div class="agent-memory-rule"></div>
      {#each view.song_skills ?? [] as skill (skill.skill)}
        <div class="agent-skill" data-tip={songSkillWords(skill)}>
          <span class="agent-skill-name">{skill.skill}</span>
          <span class="agent-skill-dots" aria-label="{level(skill)} of 10">
            {#each DOTS as dot (dot)}
              <span class:is-on={dot <= level(skill)}></span>
            {/each}
          </span>
        </div>
      {/each}
    {/if}

    <div class="agent-memory-ask">
      <span class="agent-grow"></span>
      <button
        type="button"
        class="icon-button"
        class:is-on={view.ask_first}
        role="switch"
        aria-checked={view.ask_first}
        aria-label="Ask before saving"
        data-tip={view.ask_first ? "Asks before saving" : "Saves without asking"}
        onclick={switchAskFirst}><Icon name={view.ask_first ? "lock" : "unlock"} /></button
      >
    </div>
    {#each NOTE_KINDS as kind (kind.kind)}
      {@const kept = notesOf(kind.kind)}
      {#if kept.length > 0}
        <h4 class="agent-memory-kind">{kind.words}</h4>
        {#each kept as note (note.id)}
          <div class="agent-memory-note">
            <span class="agent-memory-text">{note.text}</span>
            <span class="agent-step-time">{note.date}</span>
            <button
              type="button"
              class="icon-button is-small is-danger"
              aria-label="Forget"
              data-tip="Forget"
              onclick={() => forget(note)}><Icon name="trash" size="14px" /></button
            >
          </div>
        {/each}
      {/if}
    {/each}
  {/if}
</div>
