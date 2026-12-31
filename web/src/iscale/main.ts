import "./styles.css";
import initWasm, {
  WasmScaleEngine,
  synth_sample_rate,
  synthesize_crunch_pcm_js,
} from "../wasm/hole_wasm.js";

interface ScaleSnapshot {
  displayed_lb: number;
  displayed_value: number;
  target_lb: number;
  angle_deg: number;
  state: "intact" | "cracked";
  just_cracked: boolean;
  iphones_destroyed: number;
}

const params = new URLSearchParams(window.location.search);
const shell = document.getElementById("shell")!;
const screen = document.getElementById("screen")!;
const canvas = document.getElementById("dial-canvas") as HTMLCanvasElement;
const ctx = canvas.getContext("2d")!;
const crackOverlay = document.getElementById("crack-overlay")!;
const sketchBadge = document.getElementById("sketch-badge")!;
const drawerBackdrop = document.getElementById("drawer-backdrop")!;
const btnClose = document.getElementById("btn-close")!;
const selMode = document.getElementById("sel-mode") as HTMLSelectElement;
const selUnit = document.getElementById("sel-unit") as HTMLSelectElement;
const chkSound = document.getElementById("chk-sound") as HTMLInputElement;
const chkBadge = document.getElementById("chk-badge") as HTMLInputElement;
const btnReplace = document.getElementById("btn-replace")!;
const telWeight = document.getElementById("tel-weight")!;
const telState = document.getElementById("tel-state")!;
const telDestroyed = document.getElementById("tel-destroyed")!;

if (params.get("frame") === "iphone") shell.classList.add("framed");
if (params.get("badge") === "1") {
  sketchBadge.hidden = false;
  chkBadge.checked = true;
}

let engine: WasmScaleEngine | null = null;
let audioCtx: AudioContext | null = null;
let crunchPcm: Float32Array | null = null;
let crunchRate = 22050;
let unit: "lb" | "kg" = "lb";
const activePointers = new Set<number>();
let rampStartMs = 0;
let lastFrameMs = performance.now();
let tapTimes: number[] = [];
let cornerTimer: number | null = null;
let replaceHoldTimer: number | null = null;
let lastTapTime = 0;
let manualOverrideLb: number | null = null;

function ensureAudio(): void {
  const Ctor =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
  if (!Ctor) return;
  if (!audioCtx) audioCtx = new Ctor();
  if (audioCtx.state === "suspended") void audioCtx.resume().catch(() => {});
}

function playCrunch(): void {
  if (!chkSound.checked || !crunchPcm) return;
  ensureAudio();
  if (!audioCtx) return;
  const buf = audioCtx.createBuffer(1, crunchPcm.length, crunchRate);
  buf.getChannelData(0).set(crunchPcm);
  const src = audioCtx.createBufferSource();
  src.buffer = buf;
  src.connect(audioCtx.destination);
  src.start();
}

function triggerHaptic(): void {
  const bridge = (window as unknown as { OneBadAppAndroid?: { vibrateImpact?: () => void } })
    .OneBadAppAndroid;
  if (bridge?.vibrateImpact) {
    bridge.vibrateImpact();
    return;
  }
  navigator.vibrate?.([40, 30, 80]);
}

function drawDial(angleDeg: number): void {
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#f2f4f6";
  ctx.fillRect(0, 0, w, h);

  // Big mechanical wheel centered far below the cutout window (authentic bathroom scale)
  const cx = w * 0.5;
  const cy = h * 2.15;
  const outerR = h * 1.98;

  ctx.save();
  ctx.translate(cx, cy);
  ctx.rotate((angleDeg * Math.PI) / 180);

  // Subtle recessed wheel sheen
  ctx.beginPath();
  ctx.arc(0, 0, outerR, 0, Math.PI * 2);
  ctx.fillStyle = "#fafbfc";
  ctx.fill();

  const maxMarks = unit === "lb" ? 300 : 140;
  const degPerUnit = unit === "lb" ? 1.5 : 1.5 / 0.45359237;
  const majorStep = unit === "lb" ? 20 : 10;
  const midStep = unit === "lb" ? 10 : 5;

  for (let v = 0; v < maxMarks; v += 1) {
    const rad = ((v * degPerUnit - 90) * Math.PI) / 180;
    const isMajor = v % majorStep === 0;
    const isMid = v % midStep === 0;
    const isMinor = unit === "lb" ? v % 2 === 0 : true;
    if (!isMajor && !isMid && !isMinor) continue;

    const rOuter = outerR - 10;
    const rInner = isMajor ? outerR - 66 : isMid ? outerR - 46 : outerR - 28;

    ctx.beginPath();
    ctx.moveTo(Math.cos(rad) * rOuter, Math.sin(rad) * rOuter);
    ctx.lineTo(Math.cos(rad) * rInner, Math.sin(rad) * rInner);
    ctx.strokeStyle = isMajor ? "#181b20" : "#3a4048";
    ctx.lineWidth = isMajor ? 5 : isMid ? 3.2 : 1.8;
    ctx.stroke();

    if (isMajor) {
      ctx.save();
      ctx.rotate(rad + Math.PI / 2);
      ctx.fillStyle = "#16191e";
      ctx.font = "700 64px 'Helvetica Neue', Helvetica, Arial, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(v), 0, -(outerR - 122));
      ctx.restore();
    }
  }
  ctx.restore();

  // Fixed crimson vertical hairline needle (authentic video detail)
  ctx.save();
  ctx.fillStyle = "#cf1f2a";
  ctx.shadowColor = "rgba(0,0,0,0.35)";
  ctx.shadowBlur = 4;
  ctx.fillRect(w * 0.5 - 3.5, 0, 7, h * 0.62);
  ctx.restore();
}

function applySnapshot(snap: ScaleSnapshot): void {
  const isCracked = snap.state === "cracked";
  screen.classList.toggle("cracked", isCracked);
  crackOverlay.hidden = !isCracked;

  if (snap.just_cracked) {
    playCrunch();
    triggerHaptic();
  }

  drawDial(snap.angle_deg);
  telWeight.textContent = `${Math.round(snap.displayed_value)} ${unit}`;
  telState.textContent = snap.state;
  telDestroyed.textContent = String(snap.iphones_destroyed);
}

function tick(now: number): void {
  const dt = Math.min(0.05, (now - lastFrameMs) / 1000);
  lastFrameMs = now;

  if (engine) {
    if (manualOverrideLb === null) {
      if (activePointers.size > 0) {
        const heldS = (now - rampStartMs) / 1000;
        const norm = Math.min(1, heldS / 0.85);
        engine.apply_touch_pressure(norm, activePointers.size);
      } else {
        engine.set_target_lb(0);
      }
    }
    const snap = engine.step(dt) as ScaleSnapshot;
    applySnapshot(snap);
  }
  window.requestAnimationFrame(tick);
}

function replacePhone(): void {
  manualOverrideLb = null;
  activePointers.clear();
  if (!engine) return;
  const snap = engine.replace_iphone() as ScaleSnapshot;
  applySnapshot(snap);
}

function toggleDrawer(open?: boolean): void {
  drawerBackdrop.hidden = !(open ?? drawerBackdrop.hidden);
}

screen.addEventListener("pointerdown", (ev) => {
  if (!drawerBackdrop.hidden) return;
  ensureAudio();
  const now = performance.now();

  if (ev.clientX <= 96 && ev.clientY <= 96) {
    cornerTimer = window.setTimeout(() => {
      cornerTimer = null;
      toggleDrawer(true);
    }, 600);
    return;
  }

  // Triple-tap reveals hidden menu
  tapTimes.push(now);
  tapTimes = tapTimes.filter((t) => now - t < 550);
  if (tapTimes.length >= 3) {
    tapTimes = [];
    toggleDrawer(true);
    return;
  }

  const snap = engine?.snapshot() as ScaleSnapshot | undefined;
  if (snap?.state === "cracked") {
    if (now - lastTapTime < 350) {
      replacePhone();
      lastTapTime = 0;
      return;
    }
    lastTapTime = now;
    replaceHoldTimer = window.setTimeout(() => {
      replaceHoldTimer = null;
      replacePhone();
    }, 1500);
    return;
  }

  manualOverrideLb = null;
  if (activePointers.size === 0) rampStartMs = now;
  activePointers.add(ev.pointerId);
});

const releasePointer = (ev: PointerEvent) => {
  activePointers.delete(ev.pointerId);
  if (cornerTimer !== null) {
    window.clearTimeout(cornerTimer);
    cornerTimer = null;
  }
  if (replaceHoldTimer !== null) {
    window.clearTimeout(replaceHoldTimer);
    replaceHoldTimer = null;
  }
};

screen.addEventListener("pointerup", releasePointer);
screen.addEventListener("pointercancel", releasePointer);
screen.addEventListener("pointerleave", releasePointer);

window.addEventListener("keydown", (ev) => {
  if (ev.key === "m" || ev.key === "M" || ev.key === "Escape" || ev.key === "?") {
    toggleDrawer();
  } else if (ev.key === "r" || ev.key === "R") {
    replacePhone();
  } else if (ev.key === " " && drawerBackdrop.hidden && engine) {
    ev.preventDefault();
    ensureAudio();
    manualOverrideLb = 175;
    engine.set_target_lb(175);
  }
});

window.addEventListener("keyup", (ev) => {
  if (ev.key === " " && manualOverrideLb === 175) {
    manualOverrideLb = null;
  }
});

btnClose.addEventListener("click", () => toggleDrawer(false));
drawerBackdrop.addEventListener("click", (ev) => {
  if (ev.target === drawerBackdrop) toggleDrawer(false);
});
selMode.addEventListener("change", () => {
  engine?.set_mode(selMode.value);
  replacePhone();
});
selUnit.addEventListener("change", () => {
  unit = selUnit.value as "lb" | "kg";
  engine?.set_unit(unit);
});
chkBadge.addEventListener("change", () => {
  sketchBadge.hidden = !chkBadge.checked;
});
btnReplace.addEventListener("click", () => {
  replacePhone();
  toggleDrawer(false);
});

for (const btn of document.querySelectorAll<HTMLButtonElement>("[data-weight]")) {
  btn.addEventListener("click", () => {
    ensureAudio();
    const lb = Number(btn.dataset.weight || "0");
    if (engine) {
      if ((engine.snapshot() as ScaleSnapshot).state === "cracked") {
        engine.replace_iphone();
      }
      manualOverrideLb = lb;
      engine.set_target_lb(lb);
    }
    toggleDrawer(false);
  });
}

async function boot(): Promise<void> {
  await initWasm();
  engine = new WasmScaleEngine();
  crunchRate = synth_sample_rate();
  crunchPcm = synthesize_crunch_pcm_js();
  drawDial(0);
  lastFrameMs = performance.now();
  window.requestAnimationFrame(tick);
}

void boot();
