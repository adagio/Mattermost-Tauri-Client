<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  interface Props {
    serverUrl: string;
    onSelectChannel: (channel: any) => void;
  }

  let { serverUrl, onSelectChannel }: Props = $props();

  let teams: any[] = $state([]);
  let channels: any[] = $state([]);
  let selectedTeamId: string = $state("");
  let selectedChannelId: string = $state("");
  let loading: boolean = $state(true);
  let error: string = $state("");

  let publicChannels = $derived(
    channels.filter((c) => c.channel.type === "O")
  );
  let privateChannels = $derived(
    channels.filter((c) => c.channel.type === "P")
  );
  let directMessages = $derived(
    channels.filter(
      (c) =>
        c.channel.type === "D" || c.channel.type === "G"
    )
  );

  onMount(async () => {
    try {
      teams = await invoke("get_teams");
      if (teams.length > 0) {
        selectedTeamId = teams[0].id;
        await loadChannels(selectedTeamId);
      }
    } catch (err: any) {
      error = typeof err === "string" ? err : err.message || "Failed to load";
    } finally {
      loading = false;
    }
  });

  async function loadChannels(teamId: string) {
    loading = true;
    try {
      console.log("Loading channels for team:", teamId);
      const result = await invoke("get_channels", { teamId });
      console.log("Channels result:", result);
      channels = result as any[];
    } catch (err: any) {
      console.error("Channels error:", err);
      error = typeof err === "string" ? err : err.message || "Failed to load channels";
    } finally {
      loading = false;
    }
  }

  async function switchTeam(teamId: string) {
    selectedTeamId = teamId;
    await loadChannels(teamId);
  }

  function selectChannel(ch: any) {
    selectedChannelId = ch.channel.id;
    onSelectChannel(ch);
  }

  function channelIcon(type: string): string {
    if (type === "O") return "🌐";
    if (type === "P") return "🔒";
    if (type === "D") return "👤";
    if (type === "G") return "👥";
    return "#";
  }
</script>

<aside class="sidebar">
  {#if teams.length > 1}
    <div class="teams">
      {#each teams as team}
        <button
          class="team-btn"
          class:active={team.id === selectedTeamId}
          onclick={() => switchTeam(team.id)}
        >
          {team.display_name.charAt(0).toUpperCase()}
        </button>
      {/each}
    </div>
  {/if}

  <div class="channels-container">
    <div class="server-name">
      {teams.find((t) => t.id === selectedTeamId)?.display_name || serverUrl}
    </div>

    {#if loading}
      <div class="loading">Loading channels...</div>
    {:else if error}
      <div class="error">{error}</div>
    {:else}
      {#if publicChannels.length > 0}
        <div class="section">
          <div class="section-title">Public Channels</div>
          {#each publicChannels as ch}
            <button
              class="channel-item"
              class:active={ch.channel.id === selectedChannelId}
              onclick={() => selectChannel(ch)}
            >
              <span class="channel-name">{ch.display_name}</span>
              {#if ch.mention_count > 0}
                <span class="badge">{ch.mention_count}</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}

      {#if privateChannels.length > 0}
        <div class="section">
          <div class="section-title">Private Channels</div>
          {#each privateChannels as ch}
            <button
              class="channel-item"
              class:active={ch.channel.id === selectedChannelId}
              onclick={() => selectChannel(ch)}
            >
              <span class="channel-name">{ch.display_name}</span>
              {#if ch.mention_count > 0}
                <span class="badge">{ch.mention_count}</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}

      {#if directMessages.length > 0}
        <div class="section">
          <div class="section-title">Direct Messages</div>
          {#each directMessages as ch}
            <button
              class="channel-item"
              class:active={ch.channel.id === selectedChannelId}
              onclick={() => selectChannel(ch)}
            >
              <span class="channel-name">{ch.display_name}</span>
              {#if ch.mention_count > 0}
                <span class="badge">{ch.mention_count}</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</aside>

<style>
  .sidebar {
    width: 260px;
    min-width: 260px;
    height: 100vh;
    background: #16213e;
    border-right: 1px solid #2a2a4a;
    display: flex;
    overflow: hidden;
  }

  .teams {
    width: 50px;
    min-width: 50px;
    background: #0f0f23;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 12px;
    gap: 8px;
    border-right: 1px solid #2a2a4a;
  }

  .team-btn {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    border: none;
    background: #2a2a4a;
    color: #aaa;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
  }

  .team-btn:hover,
  .team-btn.active {
    background: #4a90d9;
    color: white;
  }

  .channels-container {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }

  .server-name {
    padding: 14px 16px;
    font-weight: 600;
    font-size: 0.9rem;
    border-bottom: 1px solid #2a2a4a;
  }

  .section {
    padding: 8px 0;
  }

  .section-title {
    padding: 6px 16px;
    font-size: 0.7rem;
    text-transform: uppercase;
    color: #666;
    font-weight: 600;
    letter-spacing: 0.5px;
  }

  .channel-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 5px 16px;
    border: none;
    background: none;
    color: #aaa;
    font-size: 0.85rem;
    cursor: pointer;
    text-align: left;
    transition: all 0.1s;
  }

  .channel-item:hover {
    background: rgba(255, 255, 255, 0.05);
    color: #f6f6f6;
  }

  .channel-item.active {
    background: rgba(74, 144, 217, 0.15);
    color: #f6f6f6;
  }

  .channel-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    background: #e74c3c;
    color: white;
    font-size: 0.65rem;
    padding: 1px 6px;
    border-radius: 10px;
    font-weight: 600;
    min-width: 18px;
    text-align: center;
  }

  .loading,
  .error {
    padding: 20px 16px;
    color: #666;
    font-size: 0.8rem;
  }

  .error {
    color: #e74c3c;
  }
</style>
