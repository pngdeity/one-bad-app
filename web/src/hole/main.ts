import "./styles.css";
import initWasm, {
  WasmHoleEngine,
  synthesize_phrase_pcm,
  synth_sample_rate,
} from "../wasm/hole_wasm.js";
import { AudioEngine } from "./audio";
import { SensorManager } from "./sensors";

interface MeasurementEvent {
  depth_m: number;
  primary: string;
  suffix: string;
  spoken_phrase: string;
  source: string;
}

const POST_IMPACT_DELAY_MS = 200;
const HOLD_THRESHOLD_MS = 220;

const params = new URLSearchParams(window.location.search);
const shell = document.getElementById("shell")!;
const screen = document.getElementById("screen")!;
const readout = document.getElementById("readout")!;
const readoutPrimary = document.getElementById("readout-primary")!;
const readoutSuffix = document.getElementById("readout-suffix")!;
const sketchBadge = document.getElementById("sketch-badge")!;
const drawerBackdrop = document.getElementById("drawer-backdrop")!;
const btnClose = document.getElementById("btn-close")!;
const selMode = document.getElementById("sel-mode") as HTMLSelectElement;
const selUnit = document.getElementById("sel-unit") as HTMLSelectElement;
const selRounding = document.getElementById("sel-rounding") as HTMLSelectElement;
const chkVoice = document.getElementById("chk-voice") as HTMLInputElement;
const chkThud = document.getElementById("chk-thud") as HTMLInputElement;
const chkBadge = document.getElementById("chk-badge") as HTMLInputElement;
const btnReset = document.getElementById("btn-reset")!;
const btnAcoustic = document.getElementById("btn-acoustic")!;
const btnSensorPerm = document.getElementById("btn-sensor-perm")!;
const telState = document.getElementById("tel-state")!;
const telImu = document.getElementById("tel-imu")!;
const telSource = document.getElementById("tel-source")!;

if (params.get("frame") === "iphone") {
  shell.classList.add("framed");
}
if (params.get("badge") === "1") {
  sketchBadge.hidden = false;
  chkBadge.checked = true;
}

const audio = new AudioEngine();
let engine: WasmHoleEngine | null = null;
let synthRate = 22050;
let wakeLockSentinel: WakeLockSentinel | null = null;
let revealTimer: number | null = null;
let lastSource = "none";
let isShowingResult = false;
let voiceEnabled = true;
let thudEnabled = true;

// Cache synthesized phrases so "four inches" plays with zero latency
const pcmCache = new Map<string, Float32Array>();

function getPhrasePcm(phrase: string): Float32Array {
  const cached = pcmCache.get(phrase);
  if (cached) return cached;
  const pcm = synthesize_phrase_pcm(phrase);
  pcmCache.set(phrase, pcm);
  return pcm;
}

function requestWakeLock(): void {
  if (!("wakeLock" in navigator) || document.visibilityState !== "visible") return;
  navigator.wakeLock
    .request("screen")
    .then((sentinel) => {
      wakeLockSentinel = sentinel;
      sentinel.addEventListener("release", () => {
        if (wakeLockSentinel === sentinel) wakeLockSentinel = null;
      });
    })
    .catch(() => {
      // Best-effort only
    });
}

function clearResult(): void {
  if (revealTimer !== null) {
    window.clearTimeout(revealTimer);
    revealTimer = null;
  }
  audio.stop();
  readout.hidden = true;
  isShowingResult = false;
  engine?.reset();
  updateTelemetry();
}

function showMeasurement(ev: MeasurementEvent, playDeskThud: boolean): void {
  if (revealTimer !== null) {
    window.clearTimeout(revealTimer);
    revealTimer = null;
  }
  lastSource = ev.source;

  if (playDeskThud && thudEnabled) {
    audio.playDeskThud();
  }
  if (!playDeskThud) {
    sensors.vibrateImpact();
  }

  // Pre-synthesize during the exact 200 ms post-impact deadpan delay
  const pcm = voiceEnabled ? getPhrasePcm(ev.spoken_phrase) : null;

  revealTimer = window.setTimeout(() => {
    revealTimer = null;
    readoutPrimary.textContent = ev.primary;
    readoutSuffix.textContent = ev.suffix;

    const isUnitWord = ev.suffix.length > 1;
    readoutSuffix.classList.toggle("is-unit-word", isUnitWord);
    readout.classList.toggle("is-long", ev.primary.length >= 3);
    readout.hidden = false;
    isShowingResult = true;

    if (pcm && voiceEnabled) {
      audio.playPcm(pcm, synthRate);
    }
    updateTelemetry();
  }, POST_IMPACT_DELAY_MS);
}

const sensors = new SensorManager({
  onAccel: (s) => {
    if (!engine) return;
    const ev = engine.push_accel(s.tMs, s.ax, s.ay, s.az) as MeasurementEvent | null;
    if (ev) {
      showMeasurement(ev, false);
    }
  },
  onAcousticFrame: (frame) => {
    if (!engine) return;
    const ev = engine.push_acoustic_frame(frame) as MeasurementEvent | null;
    if (ev) {
      sensors.stopAcoustic();
      updateAcousticButton();
      showMeasurement(ev, false);
    }
  },
});

function updateTelemetry(): void {
  telState.textContent = engine ? engine.state_label() : "loading";
  telImu.textContent = sensors.getImuLabel();
  telSource.textContent = lastSource;
}

function updateAcousticButton(): void {
  const show = selMode.value === "acoustic";
  btnAcoustic.hidden = !show;
  btnAcoustic.textContent = sensors.isAcousticActive() ? "Stop Mic Listen" : "Start Mic Listen";
}

function toggleDrawer(open?: boolean): void {
  const next = open ?? drawerBackdrop.hidden;
  drawerBackdrop.hidden = !next;
  if (next) {
    btnSensorPerm.hidden = !sensors.needsMotionPermission();
    updateAcousticButton();
    updateTelemetry();
  }
}

// Hidden gesture tracking: triple-tap anywhere or 600 ms long-press in top-left corner
let tapTimes: number[] = [];
let cornerHoldTimer: number | null = null;
let pointerDownAt = 0;
let pointerHoldTriggered = false;
let holdPebbleTimer: number | null = null;

function isTopLeftCorner(x: number, y: number): boolean {
  return x <= 96 && y <= 96;
}

screen.addEventListener("pointerdown", (ev) => {
  if (!drawerBackdrop.hidden) return;
  audio.unlock();
  requestWakeLock();

  if (sensors.needsMotionPermission()) {
    void sensors.requestMotionPermission().then(() => updateTelemetry());
  }

  pointerDownAt = performance.now();
  pointerHoldTriggered = false;

  if (isTopLeftCorner(ev.clientX, ev.clientY)) {
    cornerHoldTimer = window.setTimeout(() => {
      cornerHoldTimer = null;
      pointerHoldTriggered = true;
      if (holdPebbleTimer !== null) {
        window.clearTimeout(holdPebbleTimer);
        holdPebbleTimer = null;
      }
      toggleDrawer(true);
    }, 600);
    return;
  }

  // Track triple-tap to reveal hidden drawer
  const now = pointerDownAt;
  tapTimes.push(now);
  tapTimes = tapTimes.filter((t) => now - t < 550);
  if (tapTimes.length >= 3) {
    tapTimes = [];
    toggleDrawer(true);
    return;
  }

  // Hold-and-release pebble drop timer (>= 220 ms)
  if (engine && selMode.value !== "acoustic") {
    holdPebbleTimer = window.setTimeout(() => {
      holdPebbleTimer = null;
      pointerHoldTriggered = true;
    }, HOLD_THRESHOLD_MS);
  }
});

screen.addEventListener("pointerup", () => {
  if (cornerHoldTimer !== null) {
    window.clearTimeout(cornerHoldTimer);
    cornerHoldTimer = null;
  }
  if (holdPebbleTimer !== null) {
    window.clearTimeout(holdPebbleTimer);
    holdPebbleTimer = null;
  }
  if (!drawerBackdrop.hidden || !engine) return;

  const heldMs = performance.now() - pointerDownAt;
  if (pointerHoldTriggered && heldMs >= HOLD_THRESHOLD_MS && selMode.value !== "acoustic") {
    // Pebble release finished -> solve exact free-fall + speed-of-sound kinematics
    const ev = engine.measure_pebble_elapsed(heldMs) as MeasurementEvent;
    showMeasurement(ev, false);
    return;
  }

  // Quick click/tap: if result is showing, clear screen back to matte dark idle.
  // If idle on desktop (no IMU) or gag mode, run the iconic 4" drop simulation!
  if (isShowingResult) {
    clearResult();
  } else if (selMode.value === "acoustic") {
    void toggleAcousticListen();
  } else if (!sensors.hasImu() || selMode.value === "gag") {
    const ev = engine.trigger_gag_four_inches() as MeasurementEvent;
    showMeasurement(ev, true);
  }
});

screen.addEventListener("pointercancel", () => {
  if (cornerHoldTimer !== null) {
    window.clearTimeout(cornerHoldTimer);
    cornerHoldTimer = null;
  }
  if (holdPebbleTimer !== null) {
    window.clearTimeout(holdPebbleTimer);
    holdPebbleTimer = null;
  }
});

window.addEventListener("keydown", (ev) => {
  if (ev.key === "m" || ev.key === "M" || ev.key === "Escape" || ev.key === "?") {
    if (ev.key === "Escape" && drawerBackdrop.hidden && isShowingResult) {
      clearResult();
      return;
    }
    toggleDrawer();
    return;
  }
  if ((ev.key === " " || ev.key === "Enter") && drawerBackdrop.hidden && engine) {
    ev.preventDefault();
    audio.unlock();
    if (isShowingResult) {
      clearResult();
    } else {
      const m = engine.trigger_gag_four_inches() as MeasurementEvent;
      showMeasurement(m, true);
    }
  }
});

btnClose.addEventListener("click", () => toggleDrawer(false));
drawerBackdrop.addEventListener("click", (ev) => {
  if (ev.target === drawerBackdrop) toggleDrawer(false);
});

selMode.addEventListener("change", () => {
  if (!engine) return;
  if (sensors.isAcousticActive() && selMode.value !== "acoustic") {
    sensors.stopAcoustic();
  }
  engine.set_mode(selMode.value);
  updateAcousticButton();
  updateTelemetry();
});

selUnit.addEventListener("change", () => {
  engine?.set_unit(selUnit.value);
});

selRounding.addEventListener("change", () => {
  engine?.set_whole_rounding(selRounding.value === "whole");
});

chkVoice.addEventListener("change", () => {
  voiceEnabled = chkVoice.checked;
});

chkThud.addEventListener("change", () => {
  thudEnabled = chkThud.checked;
});

chkBadge.addEventListener("change", () => {
  sketchBadge.hidden = !chkBadge.checked;
});

btnReset.addEventListener("click", () => {
  clearResult();
  toggleDrawer(false);
});

async function toggleAcousticListen(): Promise<void> {
  if (!engine) return;
  if (sensors.isAcousticActive()) {
    sensors.stopAcoustic();
    engine.stop_acoustic();
    updateAcousticButton();
    updateTelemetry();
    return;
  }
  const ctx = audio.getContext();
  if (!ctx) return;
  const sr = await sensors.startAcoustic(ctx);
  if (sr !== null) {
    engine.start_acoustic(sr);
  }
  updateAcousticButton();
  updateTelemetry();
}

btnAcoustic.addEventListener("click", () => {
  void toggleAcousticListen();
});

btnSensorPerm.addEventListener("click", () => {
  void sensors.requestMotionPermission().then(() => {
    btnSensorPerm.hidden = !sensors.needsMotionPermission();
    updateTelemetry();
  });
});

for (const btn of document.querySelectorAll<HTMLButtonElement>("[data-sim-in]")) {
  btn.addEventListener("click", () => {
    if (!engine) return;
    audio.unlock();
    const inches = Number(btn.dataset.simIn || "4");
    const ev = engine.simulate_drop_inches(inches) as MeasurementEvent;
    toggleDrawer(false);
    showMeasurement(ev, true);
  });
}

document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") {
    requestWakeLock();
  }
});

async function boot(): Promise<void> {
  await initWasm();
  engine = new WasmHoleEngine();
  synthRate = synth_sample_rate();
  // Pre-warm the iconic phrase so first drop is instant
  getPhrasePcm("four inches");
  updateTelemetry();
  window.setInterval(() => {
    if (!drawerBackdrop.hidden) updateTelemetry();
  }, 400);
}

void boot();
