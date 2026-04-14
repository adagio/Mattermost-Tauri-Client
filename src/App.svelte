<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Login from "./lib/Login.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import MessageList from "./lib/MessageList.svelte";

  let user: any = $state(null);
  let token: string = $state("");
  let serverUrl: string = $state("");
  let selectedChannel: any = $state(null);
  let restoring: boolean = $state(true);

  onMount(async () => {
    try {
      const result: any = await invoke("restore_session");
      user = result.user;
      token = result.token;
      // Get server URL from saved session
      const saved: string = await invoke("get_saved_server_url");
      serverUrl = saved;
      // Connect WebSocket
      await invoke("connect_ws");
    } catch {
      // No saved session or expired — show login
    } finally {
      restoring = false;
    }
  });

  async function handleLogin(event: { user: any; token: string; serverUrl: string }) {
    user = event.user;
    token = event.token;
    serverUrl = event.serverUrl;

    // Save session for next time
    try {
      await invoke("save_session", {
        serverUrl: event.serverUrl,
        token: event.token,
        user: event.user,
      });
      // Connect WebSocket
      await invoke("connect_ws");
    } catch (err) {
      console.error("Failed to save session:", err);
    }
  }

  function handleSelectChannel(channel: any) {
    selectedChannel = channel;
  }
</script>

{#if restoring}
  <div class="loading-screen">
    <p>Loading...</p>
  </div>
{:else if !user}
  <Login onLogin={handleLogin} />
{:else}
  <div class="app-layout">
    <Sidebar {serverUrl} onSelectChannel={handleSelectChannel} />
    <main class="main-panel">
      {#if selectedChannel}
        <div class="channel-header">
          <h2>{selectedChannel.display_name}</h2>
          {#if selectedChannel.channel.header}
            <p class="channel-desc">{selectedChannel.channel.header}</p>
          {/if}
        </div>
        <MessageList channelId={selectedChannel.channel.id} />
      {:else}
        <div class="no-channel">
          <p>Select a channel to start</p>
        </div>
      {/if}
    </main>
  </div>
{/if}

<style>
  .loading-screen {
    width: 100%;
    height: 100vh;
    display: flex;
    justify-content: center;
    align-items: center;
    color: #666;
  }

  .app-layout {
    display: flex;
    width: 100%;
    height: 100vh;
    overflow: hidden;
  }

  .main-panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .channel-header {
    padding: 12px 20px;
    border-bottom: 1px solid #2a2a4a;
    background: #16213e;
  }

  .channel-header h2 {
    font-size: 1rem;
    font-weight: 600;
    margin: 0;
  }

  .channel-desc {
    font-size: 0.75rem;
    color: #888;
    margin-top: 2px;
  }

  .no-channel {
    flex: 1;
    display: flex;
    justify-content: center;
    align-items: center;
  }

  .no-channel p {
    color: #555;
    font-size: 0.9rem;
  }
</style>
