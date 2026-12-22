<!-- Practice lines in the rail (docs/design.md#ai-and-learning-rethought-2026-11-03):
     while a section of the player's song is practiced (PracticeLanes.svelte),
     each try in a line, a button to be coached on the last one, and what
     the looped bar needs: each skill with ten dots, its area, and the song
     and bar it came from (src-tauri/src/song_skills.rs). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { MemoryView, SongSkillView } from "./agent";
  import Icon from "./Icon.svelte";
  import { offsetWords, type PracticeTry, type PracticeView, type Tally } from "./practice";

  interface Props {
    // Sends "Coach me on try N." to the agent.
    onCoach: (number: number) => void;
    // Whether the agent is answering, so the coach button waits.
    working: boolean;
  }
  let { onCoach, working }: Props = $props();

  const DOTS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
  const AREA_WORDS: Record<string, string> = {
    technique: "Technique",
    rhythm: "Rhythm",
    harmony: "Harmony",
    ear: "Ear",
    improvising: "Improvising",
    pieces: "Pieces",
  };
  // How many tries the rail lists, newest last.
  const SHOWN_TRIES = 5;

  let view = $state<PracticeView | null>(null);
  let skills = $state<SongSkillView[]>([]);

  let song = $derived(view?.piece?.song ?? null);
  let tries = $derived(view?.tries ?? []);
  let shownTries = $derived(tries.slice(-SHOWN_TRIES));
  let loopBar: number | null = $derived.by(() => {
    const section = view?.settings?.section ?? null;
    if (section === null) {
      return null;
    }
    return Number(section.replace("Bar ", ""));
  });
  let barSkills: string[] = $derived.by(() => {
    if (song === null || loopBar === null) {
      return [];
    }
    return song.bar_skills[loopBar - 1] ?? [];
  });

  onMount(() => {
    invoke<PracticeView>("practice_view").then((found) => {
      view = found;
    });
    readSkills();
    const unlistenView = listen<PracticeView>("practice", (event) => {
      view = event.payload;
    });
    const unlistenTry = listen("practice-try", () => {
      readSkills();
    });
    return () => {
      unlistenView.then((unlisten) => unlisten());
      unlistenTry.then((unlisten) => unlisten());
    };
  });

  async function readSkills() {
    try {
      const memory = await invoke<MemoryView>("memory_view");
      skills = memory.song_skills ?? [];
    } catch {
      skills = [];
    }
  }

  // The share of a hand's notes hit, for its bar.
  function hitShare(tally: Tally): number {
    if (tally.notes === 0) {
      return 0;
    }
    return (tally.hits / tally.notes) * 100;
  }

  function handsOf(attempt: PracticeTry): { hand: string; name: string; tally: Tally }[] {
    const hands: { hand: string; name: string; tally: Tally }[] = [];
    if (attempt.left !== null && attempt.left !== undefined) {
      hands.push({ hand: "L", name: "Left", tally: attempt.left });
    }
    if (attempt.right !== null && attempt.right !== undefined) {
      hands.push({ hand: "R", name: "Right", tally: attempt.right });
    }
    return hands;
  }

  function skillOf(name: string): SongSkillView | null {
    for (const skill of skills) {
      if (skill.skill === name) {
        return skill;
      }
    }
    return null;
  }

  function levelOf(name: string): number {
    const level = skillOf(name)?.level;
    if (level === null || level === undefined) {
      return 0;
    }
    return level;
  }

  function skillWords(name: string): string {
    const skill = skillOf(name);
    if (skill === null) {
      return "new";
    }
    const area = AREA_WORDS[skill.area] ?? skill.area;
    if (skill.from === null) {
      return area;
    }
    return `${area} · ${skill.from.song} bar ${skill.from.bar}`;
  }
</script>

{#if view !== null && view.set && song !== null}
  <div class="agent-jam">
    <div class="agent-jam-top">
      <span class="icon-label" data-tip="Practice"><Icon name="target" size="18px" /></span>
      <span class="agent-jam-title">{song.section}</span>
      <span class="agent-quiet">{song.track}</span>
      <span class="agent-grow"></span>
      {#if song.left_out > 0}
        <span class="agent-count-chip" data-tip="Notes with no key"><Icon name="none" size="12px" /> {song.left_out}</span>
      {/if}
      {#if tries.length > 0}
        {@const last = tries[tries.length - 1]}
        <button
          type="button"
          class="icon-button is-framed"
          aria-label={`Coach me on try ${last.try}`}
          data-tip={`Coach me on try ${last.try}`}
          disabled={working}
          onclick={() => onCoach(last.try)}><Icon name="learn" /></button
        >
      {/if}
    </div>
    {#each shownTries as attempt (attempt.try)}
      <div class="agent-try">
        <span class="agent-try-number" class:is-clean={attempt.clean} data-tip={attempt.clean ? "Clean try" : "Try"}
          >{attempt.try}</span
        >
        <span class="agent-quiet" data-tip="Tempo">{attempt.tempo}</span>
        {#each handsOf(attempt) as part (part.hand)}
          <span
            class="agent-try-hand"
            data-tip={`${part.name} ${part.tally.hits}/${part.tally.notes}, ${offsetWords(part.tally.mean_offset_ms)}`}
          >
            {part.hand}
            <span class="agent-try-bar"><i style:width={`${hitShare(part.tally)}%`}></i></span>
          </span>
        {/each}
      </div>
    {/each}
    {#if loopBar !== null}
      <span class="agent-count-chip" data-tip="Loops until clean twice"><Icon name="loop" size="12px" /> {loopBar}</span>
      {#each barSkills as name (name)}
        <div class="agent-skill" data-tip={skillWords(name)}>
          <span class="agent-skill-name">{name}</span>
          <span class="agent-skill-dots" aria-label="{levelOf(name)} of 10">
            {#each DOTS as dot (dot)}
              <span class:is-on={dot <= levelOf(name)}></span>
            {/each}
          </span>
        </div>
      {/each}
    {/if}
  </div>
{/if}
