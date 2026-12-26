<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  Copyright (c) The GeekCast Radio Network, LLC.
  This file is part of Altered Audio Editor.

  Video panel. Shows the session's reference video at the playhead, with a
  timecode. By default the web view's own video player shows the picture: it
  decodes on the graphics card and plays smoothly, kept in step with the
  playhead, and its sound is muted (the session plays the sound). Files that
  player cannot open, or the Frame decoder setting, use the app's frame
  decoder instead, which draws one picture at a time on a canvas.
-->
<script lang="ts">
  import type { CommandRunner } from "../../stores/media-pool";
  import type { SessionDoc, SessionStore, VideoRefDoc } from "../../stores/session";
  import type { TransportState, TransportStore } from "../../stores/transport";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { videoAllowPlayer, videoClose, videoFrame, videoLogPage, videoOpen, videoPick, videoProbe, videoRoute, videoSetBuiltIn, videoSetHardware, videoStats, videoSupport } from "../../app/core";
  import { settings } from "../../stores/settings";
  import { recordDraw, recordPicture, recordPictureSize } from "../../app/perf-log";
  import {
    askWidth,
    coastSeconds,
    isSmallStepBack,
    PictureScale,
    decodePicture,
    describeVideo,
    errorText,
    needsFrame,
    playerRate,
    samePath,
    timecode,
    videoTime,
    videoWaiting,
    type VideoMeta,
    type VideoStats,
  } from "../../app/video";

  interface Props {
    session: SessionStore;
    transport: TransportStore;
    runner: CommandRunner;
    /** The Waveform editor's edit list, transport, open file and mode, so the picture follows it too. */
    wave?: SessionStore;
    waveTransport?: TransportStore;
    waveFile?: { subscribe: (run: (f: { path: string } | null) => void) => () => void };
    editorMode?: { subscribe: (run: (e: { mode: string }) => void) => () => void };
    onError?: (error: unknown) => void;
  }

  const { session, transport, runner, wave, waveTransport, waveFile, editorMode, onError = console.error }: Props = $props();

  let wdoc = $state<SessionDoc | null>(null);
  $effect(() => wave?.subscribe((d) => (wdoc = d)));
  let wtp = $state<TransportState | null>(null);
  $effect(() => waveTransport?.subscribe((t) => (wtp = t)));
  let wpath = $state<string | null>(null);
  $effect(() => waveFile?.subscribe((f) => (wpath = f?.path ?? null)));
  let inWaveform = $state(false);
  $effect(() => editorMode?.subscribe((e) => (inWaveform = e.mode === "waveform")));

  let doc = $state<SessionDoc | null>(null);
  $effect(() =>
    session.subscribe((d) => {
      doc = d;
    }),
  );
  let tp = $state<TransportState | null>(null);
  $effect(() =>
    transport.subscribe((t) => {
      tp = t;
    }),
  );

  /** Why pictures can't be shown on this system, or null when they can. */
  let unsupported = $state<string | null>(null);
  void videoSupport().catch((e) => {
    unsupported = typeof e === "string" ? e : "Video is not available on this system.";
  });

  // Asking the system for a hardware decoder is off unless the person turns it on.
  const HARDWARE_KEY = "aae.video.hardware";
  function storedHardware(): boolean {
    try {
      return localStorage.getItem(HARDWARE_KEY) === "1";
    } catch {
      return false;
    }
  }
  const savedHardware = storedHardware();
  let hardware = $state(savedHardware);
  // Videos wait for this, so the saved choice applies to the first one opened.
  const ready: Promise<unknown> = Promise.all([
    videoSetHardware(savedHardware),
    videoSetBuiltIn(settings.current.videoBuiltIn),
  ]).catch(() => undefined);
  // Settings > Video picks the built-in decoder. A change reopens the picture.
  let builtIn = settings.current.videoBuiltIn;
  $effect(() =>
    settings.subscribe((s) => {
      if (s.videoBuiltIn === builtIn) return;
      builtIn = s.videoBuiltIn;
      void videoSetBuiltIn(builtIn)
        .then(() => {
          const old = open;
          open = null;
          if (old) void videoClose(old.id).catch(() => undefined);
        })
        .catch(() => undefined);
    }),
  );

  // Settings > Video can turn the picture off: nothing is decoded, the sound plays as usual.
  let showPicture = $state(settings.current.videoPicture);
  $effect(() => settings.subscribe((s) => (showPicture = s.videoPicture)));
  $effect(() => settings.subscribe((s) => pictureScale.setMode(s.videoResolution)));

  const video = $derived<VideoRefDoc | null>(doc?.video ?? null);
  const rate = $derived(doc?.sample_rate ?? 48000);
  // In the Waveform editor, the picture follows that file's playhead when the file is the video itself.
  const followWave = $derived(inWaveform && !!video && !!wdoc && samePath(wpath, video.path));
  const seconds = $derived(
    followWave && wdoc
      ? ((wtp?.playing ? wtp.position : wdoc.view.playhead) as number) / (wdoc.sample_rate || 48000)
      : (((tp?.playing ? tp.position : (doc?.view.playhead ?? 0)) as number) / rate),
  );
  const offset = $derived(followWave ? 0 : (video?.offset ?? 0));
  const playing = $derived(followWave ? !!wtp?.playing : !!tp?.playing);

  // The system video player. `playerOk` is null while it tries the file, true when it plays it,
  // false when it cannot (the frame decoder takes over).
  let useFrames = $state(settings.current.videoPlayer === "frames");
  $effect(() => settings.subscribe((s) => (useFrames = s.videoPlayer === "frames")));
  let player = $state<HTMLVideoElement | null>(null);
  let playerSrc = $state<string | null>(null);
  let playerOk = $state<boolean | null>(null);
  let playerDur = $state(0);
  let playerMeta = $state<VideoMeta | null>(null);
  let playerKey = "";
  $effect(() => {
    const path = showPicture ? (video?.path ?? null) : null;
    const key = `${path ?? ""}|${useFrames}`;
    if (key === playerKey) return;
    playerKey = key;
    playerSrc = null;
    playerDur = 0;
    playerMeta = null;
    if (!path || useFrames) {
      playerOk = false;
      return;
    }
    playerOk = null;
    void videoAllowPlayer(path)
      .then(() => {
        if (playerKey === key) playerSrc = convertFileSrc(path);
      })
      .catch(() => {
        if (playerKey === key) playerOk = false;
      });
    // The frame rate and size for the timecode and details line. Not needed to play.
    void videoProbe(path)
      .then((m) => {
        if (playerKey === key) playerMeta = m;
      })
      .catch(() => undefined);
  });
  function playerLoaded() {
    if (!player) return;
    playerDur = Number.isFinite(player.duration) ? player.duration : 0;
    playerOk = player.videoWidth > 0;
  }
  function playerFailed() {
    playerOk = false;
  }
  const playerTarget = $derived(playerOk && video && playerDur > 0 ? videoTime(seconds, offset, playerDur) : null);

  // Keep the player in step with the playhead: it plays on its own while the session plays,
  // with its speed nudged so it neither runs ahead nor falls behind, and it seeks when the
  // playhead jumps or while stopped.
  $effect(() => {
    const el = player;
    if (!el || playerOk !== true) return;
    const t = playerTarget;
    if (t === null) {
      if (!el.paused) el.pause();
      return;
    }
    const frame = 1 / (playerMeta?.fps || 30);
    if (playing) {
      // A seek is under way: leave it alone until it lands, then pick up from where the playhead is by then.
      if (el.seeking) return;
      const ahead = el.currentTime - t;
      if (el.paused || Math.abs(ahead) > 0.5) {
        // Seek while paused and play again once it lands, the way a stop and play does. A seek made
        // while the picture plays can land a second or more off in a file with far-apart key frames.
        el.playbackRate = 1;
        if (!el.paused) el.pause();
        const resume = () => {
          if (!playing || player !== el) return;
          const now = playerTarget;
          if (now !== null && Math.abs(el.currentTime - now) > 0.3) el.currentTime = now;
          void el.play().catch(() => undefined);
        };
        if (Math.abs(el.currentTime - t) < frame) resume();
        else {
          el.addEventListener("seeked", resume, { once: true });
          el.currentTime = t;
        }
      } else {
        el.playbackRate = playerRate(ahead);
        if (el.paused) void el.play().catch(() => undefined);
      }
    } else {
      if (!el.paused) el.pause();
      el.playbackRate = 1;
      if (Math.abs(el.currentTime - t) > frame / 2) el.currentTime = t;
    }
  });
  // How smoothly the player is going, for the details line.
  let dropped = $state<{ total: number; dropped: number } | null>(null);
  $effect(() => {
    const el = player;
    if (!el || playerOk !== true) return;
    const timer = setInterval(() => {
      const q = el.getVideoPlaybackQuality?.();
      if (q) dropped = { total: q.totalVideoFrames, dropped: q.droppedVideoFrames };
      // For the playback log: how far the system player is from the playhead while the session plays.
      const t = playerTarget;
      if (settings.current.videoLog && playing && t !== null) {
        const line = `player  ahead=${((el.currentTime - t) * 1000).toFixed(0)}ms  rate=${el.playbackRate.toFixed(3)}  seeking=${el.seeking}  dropped=${q?.droppedVideoFrames ?? "?"}/${q?.totalVideoFrames ?? "?"}`;
        void videoLogPage([line]).catch(() => undefined);
      }
    }, 1000);
    return () => clearInterval(timer);
  });

  // The open reader for the current file.
  let open = $state<{ id: number; path: string; meta: VideoMeta } | null>(null);
  let problem = $state<string | null>(null);
  let opening = 0;

  $effect(() => {
    const path = showPicture && playerOk === false ? (video?.path ?? null) : null;
    if (unsupported) return;
    if (open && open.path === path) return;
    const old = open;
    open = null;
    problem = null;
    last = null;
    clear();
    if (old) void videoClose(old.id).catch(() => undefined);
    if (!path) return;
    const mine = ++opening;
    void ready
      .then(() => videoOpen(path))
      .then((o) => {
        if (mine !== opening) {
          void videoClose(o.id).catch(() => undefined);
          return;
        }
        open = { id: o.id, path, meta: o.meta };
      })
      .catch((e) => {
        if (mine === opening) problem = errorText(e, "Could not open that video.");
      });
  });
  // Let go of the file when the panel goes away.
  $effect(() => () => {
    opening++;
    if (open) void videoClose(open.id).catch(() => undefined);
  });

  // How decoding is going, refreshed once a second while a video is open.
  let stats = $state<VideoStats | null>(null);
  $effect(() => {
    stats = null;
    const o = open;
    if (!o) return;
    const id = o.id;
    const tick = () =>
      void videoStats(id)
        .then((s) => {
          if (open?.id === id) stats = s;
        })
        .catch(() => undefined);
    tick();
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  });

  async function setHardware(on: boolean) {
    hardware = on;
    try {
      localStorage.setItem(HARDWARE_KEY, on ? "1" : "0");
    } catch {
      // Storage can be blocked; the choice then lasts until the app closes.
    }
    try {
      await videoSetHardware(on);
    } catch (e) {
      onError(e);
      return;
    }
    // Reopen the picture so the new choice takes effect.
    const old = open;
    open = null;
    if (old) void videoClose(old.id).catch(() => undefined);
  }

  let canvas = $state<HTMLCanvasElement | null>(null);
  let wrap = $state<HTMLDivElement | null>(null);
  let width = $state(320);

  const target = $derived(open && video ? videoTime(seconds, offset, open.meta.duration) : null);
  let last: number | null = null;
  // The time of the picture on screen (the decoder's own time, not the one asked for), for the lag readout.
  let picTime = $state<number | null>(null);
  let busy = false;
  let wanted: { time: number | null; id: number; width: number } | null = null;

  function clear() {
    const c = canvas?.getContext("2d");
    if (c && canvas) {
      c.fillStyle = "#000";
      c.fillRect(0, 0, canvas.width, canvas.height);
    }
  }

  // Ask for a picture when the playhead moved a frame; one request at a time, newest wins.
  $effect(() => {
    if (!open) return;
    // While playing, the loop below asks for pictures on its own clock.
    if (playing) return;
    const next = target;
    if (!needsFrame(last, next, open.meta.fps)) return;
    wanted = {
      time: next,
      id: open.id,
      width: askWidth(width * pictureScale.scale, window.devicePixelRatio || 1, open.meta.width),
    };
    if (sharpTimer) clearTimeout(sharpTimer);
    pump();
  });

  // While playing, the playhead number arrives about 28 times a second, and asking for one picture
  // per update capped playback near that rate with uneven gaps (playback logs, 2026-12-20). So the
  // panel keeps its own clock between updates and asks at the screen's refresh for the picture the
  // playhead will have reached when it arrives, one video frame at a time. The clock is held for
  // 150 ms at most, so a stalled transport does not run the picture away from the sound.
  let posBase = 0;
  let posAt = 0;
  let leadMs = 30;
  $effect(() => {
    posBase = seconds;
    posAt = performance.now();
  });
  $effect(() => {
    if (!open || !playing) return;
    let raf = 0;
    // Only pictures asked for during this run of playback count for the step-back guard, so a seek
    // while stopped, then play from a slightly earlier spot, is never held.
    let asked = false;
    const tick = () => {
      raf = requestAnimationFrame(tick);
      const m = open;
      if (!m || !video) return;
      const est = videoTime(coastSeconds(posBase, posAt, performance.now(), leadMs, 150), offset, m.meta.duration);
      const ref = lastAsked ?? last;
      // A small step back in the panel's own clock would send the decoder back to an earlier
      // keyframe and empty its line (playback logs, 2026-12-22), so the picture on screen stays.
      if (asked && isSmallStepBack(lastAsked, est, 0.25)) {
        win.back++;
        return;
      }
      if (est === null) {
        if (ref === null) return;
      } else if (!needsFrame(ref, est, m.meta.fps)) return;
      wanted = { time: est, id: m.id, width: askWidth(width * pictureScale.scale, window.devicePixelRatio || 1, m.meta.width) };
      asked = true;
      if (sharpTimer) clearTimeout(sharpTimer);
      pump();
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });

  // While playing, the picture size follows what the machine can keep up with (see PictureScale).
  const pictureScale = new PictureScale();
  let sharpTimer: ReturnType<typeof setTimeout> | null = null;
  /** The picture on screen is smaller than the last request asked for. */
  let small = false;
  /** When the pictures stop coming, the one on screen is asked for again at full size. */
  function sharpenSoon() {
    if (sharpTimer) clearTimeout(sharpTimer);
    // A picture that was ready can be smaller than what was asked for just now.
    if (pictureScale.scale >= 1 && !small) return;
    small = false;
    sharpTimer = setTimeout(() => {
      sharpTimer = null;
      pictureScale.reset();
      if (!open || last === null) return;
      wanted = { time: last, id: open.id, width: askWidth(width, window.devicePixelRatio || 1, open.meta.width) };
      pump();
    }, 400);
  }

  // The playback log gets what only this page can measure: how long a picture takes to arrive and
  // paint, and the gaps between pictures. One summary line a second keeps the log small enough to
  // post (a line per picture made logs too long to attach).
  let lastDone = 0;
  let win = { start: 0, n: 0, get: 0, getMax: 0, paintMax: 0, gap: 0, gapMax: 0, mid: 0, late: 0, back: 0, at: 0, route: "" };
  function flushPictureLog(now: number) {
    if (win.n === 0) return;
    const line =
      `${win.n} pictures  get avg=${(win.get / win.n).toFixed(1)}ms max=${win.getMax.toFixed(1)}ms  ` +
      `paint max=${win.paintMax.toFixed(1)}ms  gap avg=${(win.gap / win.n).toFixed(1)}ms max=${win.gapMax.toFixed(0)}ms  ` +
      `gaps 45-100ms=${win.mid}  over 100ms=${win.late}  held-back=${win.back}  at=${win.at.toFixed(2)}  route=${win.route}  lead=${leadMs.toFixed(0)}ms`;
    win = { start: now, n: 0, get: 0, getMax: 0, paintMax: 0, gap: 0, gapMax: 0, mid: 0, late: 0, back: 0, at: 0, route: "" };
    void videoLogPage([line]).catch(() => {});
  }
  function logPicture(at: number, get: number, paint: number, _p: { width: number; height: number }, route: string) {
    if (!settings.current.videoLog) return;
    const now = performance.now();
    // A long pause (a jump, a stop) is not a gap between pictures.
    const gap = lastDone && now - lastDone < 2000 ? now - lastDone : 0;
    lastDone = now;
    if (win.n === 0) win.start = now;
    win.n++;
    win.get += get;
    win.getMax = Math.max(win.getMax, get);
    win.paintMax = Math.max(win.paintMax, paint);
    win.gap += gap;
    win.gapMax = Math.max(win.gapMax, gap);
    if (gap > 100) win.late++;
    else if (gap > 45) win.mid++;
    win.at = at;
    win.route = route;
    if (now - win.start >= 1000) flushPictureLog(now);
  }

  // Pictures in flight. One at a time capped playback near 16 pictures a second, because each
  // round trip between the page and the decoder took about 60 ms while the decoder itself needed
  // about 14 (playback logs, 2026-12-17). Close behind the last request, several go at once.
  const MAX_IN_FLIGHT = 3;
  let inFlight = 0;
  let seq = 0;
  let paintedSeq = 0;
  let lastAsked: number | null = null;
  let lastPaintAt = 0;

  /** Whether this request may go while others are still out: the same video, a little ahead. */
  function mayOverlap(w: { time: number | null; id: number }): boolean {
    return w.time !== null && lastAsked !== null && open?.id === w.id && w.time > lastAsked && w.time - lastAsked < 0.5;
  }

  function pump() {
    while (wanted) {
      const w = wanted;
      if (w.time === null) {
        wanted = null;
        last = null;
        lastAsked = null;
        paintedSeq = ++seq;
        clear();
        continue;
      }
      if (inFlight >= MAX_IN_FLIGHT || (inFlight > 0 && !mayOverlap(w))) return;
      wanted = null;
      void fetchOne(w);
    }
  }

  async function fetchOne(w: { time: number | null; id: number; width: number }) {
    if (w.time === null) return;
    const mine = ++seq;
    const overlapped = inFlight > 0;
    inFlight++;
    lastAsked = w.time;
    try {
      const t0 = performance.now();
      const fast = settings.current.videoFastRoute;
      const route = videoRoute(fast);
      const raw = await videoFrame(w.id, w.time, w.width, fast);
      const tGot = performance.now();
      recordDraw("video picture get (decode and transfer)", tGot - t0);
      leadMs = Math.min(80, Math.max(0, leadMs * 0.8 + (tGot - t0) * 0.2));
      if (mine < paintedSeq) return; // a newer picture is already on screen
      const pic = decodePicture(raw);
      if (!pic) {
        problem = "The decoder sent a picture the panel could not read.";
        last = w.time;
        return;
      }
      if (!canvas || open?.id !== w.id) return;
      if (canvas.width !== pic.width || canvas.height !== pic.height) {
        canvas.width = pic.width;
        canvas.height = pic.height;
      }
      const tPaint = performance.now();
      canvas.getContext("2d")?.putImageData(new ImageData(pic.rgba, pic.width, pic.height), 0, 0);
      const paintMs = performance.now() - tPaint;
      recordDraw("video paint", paintMs);
      logPicture(w.time, tGot - t0, paintMs, pic, route);
      recordPictureSize(pic.width, pic.height);
      const now = performance.now();
      // With pictures overlapping, one round trip is longer than the time between pictures.
      let took = now - t0;
      if (overlapped && lastPaintAt > 0) took = Math.min(took, now - lastPaintAt);
      lastPaintAt = now;
      const budget = open.meta.fps > 0 ? 1000 / open.meta.fps : 40;
      recordPicture(took, budget);
      pictureScale.record(took, budget);
      paintedSeq = mine;
      last = w.time;
      picTime = pic.time;
      small = pic.width < Math.min(w.width, open.meta.width) * 0.95;
      problem = null;
    } catch (e) {
      console.error(e);
      problem = errorText(e, "Could not read a picture.");
      last = w.time;
    } finally {
      inFlight--;
      if (wanted) pump();
      if (inFlight === 0 && !wanted) sharpenSoon();
    }
  }

  // The panel's width sets the picture's size.
  $effect(() => {
    if (!wrap) return;
    const ro = new ResizeObserver((entries) => {
      const r = entries[0]?.contentRect;
      if (!r?.width) return;
      // The picture sits inside the box with its shape kept, so a short box limits its width.
      const m = open?.meta;
      const byHeight = m && m.width > 0 && m.height > 0 && r.height > 0 ? (r.height * m.width) / m.height : Infinity;
      width = Math.max(16, Math.min(r.width, byHeight));
    });
    ro.observe(wrap);
    return () => ro.disconnect();
  });

  async function choose() {
    try {
      const path = await videoPick();
      if (!path) return;
      await session.edit("Open Video Reference", { op: "set_video", video: { path, offset: video?.offset ?? 0 } }, runner);
    } catch (e) {
      onError(e);
    }
  }

  async function remove() {
    try {
      await session.edit("Remove Video Reference", { op: "set_video", video: null }, runner);
    } catch (e) {
      onError(e);
    }
  }

  async function setOffset(text: string) {
    if (!video) return;
    const v = Number.parseFloat(text);
    if (!Number.isFinite(v) || v === video.offset) return;
    try {
      await session.edit("Move Video", { op: "set_video", video: { path: video.path, offset: v } }, runner);
    } catch (e) {
      onError(e);
    }
  }

  const usingPlayer = $derived(playerOk !== false);
  const fps = $derived((usingPlayer ? playerMeta?.fps : open?.meta.fps) ?? 25);
  const nowTarget = $derived(usingPlayer ? playerTarget : target);
  const shown = $derived(nowTarget ?? 0);
  const duration = $derived(usingPlayer ? playerDur : (open?.meta.duration ?? 0));
  const waiting = $derived(video && duration > 0 ? videoWaiting(seconds, offset, duration) : null);
  /** While playing with the frame decoder: how far the picture is behind (or ahead of) the playhead. */
  const lagText = $derived.by(() => {
    if (!playing || picTime === null || target === null) return "";
    const lag = target - picTime;
    return Math.abs(lag) < 0.25 ? "" : ` | picture ${Math.abs(lag).toFixed(1)} s ${lag > 0 ? "behind" : "ahead of"} the playhead`;
  });
  const playerDetails = $derived.by(() => {
    if (playerOk !== true || !player) return null;
    const parts = [`${player.videoWidth}x${player.videoHeight}`];
    if (playerMeta?.fps) parts.push(`${Math.round(playerMeta.fps * 100) / 100} fps`);
    if (dropped && dropped.total > 0) parts.push(`${dropped.dropped} of ${dropped.total} frames dropped`);
    parts.push("system video player");
    return parts.join(" | ");
  });
</script>

<div class="video">
  {#if unsupported && playerOk === false && video && showPicture}
    <p class="note">{unsupported}</p>
  {:else if !showPicture && video}
    <p class="note">The video picture is off in Edit &gt; Settings &gt; Video. The video's sound plays as usual.</p>
  {:else if !video}
    <p class="note">No video yet. Pick one to line your edit up against the picture.</p>
    <button type="button" onclick={choose} disabled={!doc}>Open Video...</button>
  {:else}
    <div class="stage" bind:this={wrap}>
      {#if usingPlayer && playerSrc}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          bind:this={player}
          src={playerSrc}
          muted
          playsinline
          preload="auto"
          disablepictureinpicture
          aria-label="Video picture"
          class:hidden={playerOk === true && playerTarget === null}
          onloadedmetadata={playerLoaded}
          onerror={playerFailed}
        ></video>
      {:else}
        <canvas bind:this={canvas} aria-label="Video picture"></canvas>
      {/if}
      <span class="tc" aria-label="Video timecode">{nowTarget === null ? "--:--:--:--" : timecode(shown, fps)}</span>
    </div>
    {#if problem}<p class="note err">{problem}</p>{:else if waiting}<p class="note">{waiting}</p>{/if}
    <div class="row">
      <label title="Where the video begins on the session's timeline, in seconds. It does not jump the playhead: the picture shows once the playhead reaches it. 0 puts the first picture at the start of the session.">
        Video starts at (s)
        <input
          type="number"
          step="0.001"
          value={video.offset}
          onchange={(e) => void setOffset(e.currentTarget.value)}
        />
      </label>
      <button type="button" onclick={choose}>Change...</button>
      <button type="button" onclick={remove}>Remove</button>
    </div>
    <p class="path" title={video.path}>{video.path}</p>
    {#if playerDetails}<p class="path" aria-label="Video details">{playerDetails}</p>
    {:else if open}<p class="path" aria-label="Video details">{describeVideo(open.meta, stats)}{lagText}</p>{/if}
    <!-- Always takes its row, hidden for the system player, so the picture is the same size with either decoder. -->
    <label class="hw" class:hidden-row={usingPlayer} title="Asks the system for a hardware decoder. If that fails the video opens with software decoding instead.">
      <input type="checkbox" checked={hardware} disabled={usingPlayer} onchange={(e) => void setHardware(e.currentTarget.checked)} />
      Try hardware decoding for smoother playback
    </label>
  {/if}
</div>

<style>
  .video {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px;
    height: 100%;
    box-sizing: border-box;
    overflow: auto;
  }
  /* The picture takes whatever height the panel has left over, so a tall panel is not half empty. */
  .stage {
    position: relative;
    flex: 1 1 160px;
    min-height: 100px;
    background: #000;
    line-height: 0;
  }
  canvas,
  video {
    width: 100%;
    height: 100%;
    display: block;
    object-fit: contain;
    background: #000;
  }
  .hidden-row {
    visibility: hidden;
  }
  video.hidden {
    visibility: hidden;
  }
  .tc {
    position: absolute;
    left: 6px;
    bottom: 6px;
    line-height: 1;
    padding: 2px 5px;
    font: 12px/1 ui-monospace, Consolas, monospace;
    color: #fff;
    background: rgba(0, 0, 0, 0.6);
    border-radius: 3px;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
  }
  .row label {
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .row input {
    width: 7em;
  }
  .note {
    margin: 0;
    opacity: 0.8;
  }
  .err {
    color: var(--error, #e5484d);
    opacity: 1;
  }
  .hw {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
  }
  .path {
    margin: 0;
    font-size: 11px;
    opacity: 0.6;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
