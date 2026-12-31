import "./styles.css";
import initWasm, {
  check_birthday_js,
  days_in_month_js,
  synth_sample_rate,
  synthesize_picker_tick_pcm_js,
} from "../wasm/hole_wasm.js";

interface BirthdayResult {
  is_birthday: boolean;
  days_until: number;
  headline: string;
  detail: string;
}

const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];
const ITEM_H = 40;

const params = new URLSearchParams(window.location.search);
const shell = document.getElementById("shell")!;
const wheelMonth = document.getElementById("wheel-month")!;
const wheelDay = document.getElementById("wheel-day")!;
const selectedLabel = document.getElementById("selected-label")!;
const btnCheck = document.getElementById("btn-check")!;
const resultArea = document.getElementById("result-area")!;
const resultHeadline = document.getElementById("result-headline")!;
const resultDetail = document.getElementById("result-detail")!;
const confettiCanvas = document.getElementById("confetti-canvas") as HTMLCanvasElement;
const sketchBadge = document.getElementById("sketch-badge")!;
const drawerBackdrop = document.getElementById("drawer-backdrop")!;
const btnInfo = document.getElementById("btn-info")!;
const btnClose = document.getElementById("btn-close")!;
const inpName = document.getElementById("inp-name") as HTMLInputElement;
const chkDays = document.getElementById("chk-days") as HTMLInputElement;
const chkTick = document.getElementById("chk-tick") as HTMLInputElement;
const chkBadge = document.getElementById("chk-badge") as HTMLInputElement;
const btnSetToday = document.getElementById("btn-set-today")!;

if (params.get("frame") === "iphone") shell.classList.add("framed");
if (params.get("badge") === "1") {
  sketchBadge.hidden = false;
  chkBadge.checked = true;
}

let birthMonth = 1;
let birthDay = 1;
let wasmReady = false;
let audioCtx: AudioContext | null = null;
let tickPcm: Float32Array | null = null;
let tickRate = 22050;
let lastMonthTick = 1;
let lastDayTick = 1;

function ensureAudio(): void {
  const Ctor =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
  if (!Ctor) return;
  if (!audioCtx) audioCtx = new Ctor();
  if (audioCtx.state === "suspended") void audioCtx.resume().catch(() => {});
}

function playTick(): void {
  if (!chkTick.checked || !tickPcm) return;
  ensureAudio();
  if (!audioCtx) return;
  const buf = audioCtx.createBuffer(1, tickPcm.length, tickRate);
  buf.getChannelData(0).set(tickPcm);
  const src = audioCtx.createBufferSource();
  src.buffer = buf;
  src.connect(audioCtx.destination);
  src.start();
}

function updateSelectedText(): void {
  selectedLabel.textContent = `${MONTHS[birthMonth - 1]} ${birthDay}`;
  for (const el of wheelMonth.querySelectorAll<HTMLElement>(".wheel-item")) {
    el.classList.toggle("is-selected", Number(el.dataset.val) === birthMonth);
  }
  for (const el of wheelDay.querySelectorAll<HTMLElement>(".wheel-item")) {
    el.classList.toggle("is-selected", Number(el.dataset.val) === birthDay);
  }
}

function buildMonthWheel(): void {
  wheelMonth.innerHTML = "";
  MONTHS.forEach((label, idx) => {
    const val = idx + 1;
    const item = document.createElement("div");
    item.className = "wheel-item";
    item.dataset.val = String(val);
    item.textContent = label;
    item.addEventListener("click", () => {
      wheelMonth.scrollTo({ top: idx * ITEM_H, behavior: "smooth" });
    });
    wheelMonth.appendChild(item);
  });
}

function buildDayWheel(maxDays: number): void {
  const clamped = Math.min(birthDay, maxDays);
  wheelDay.innerHTML = "";
  for (let d = 1; d <= maxDays; d += 1) {
    const item = document.createElement("div");
    item.className = "wheel-item";
    item.dataset.val = String(d);
    item.textContent = String(d);
    item.addEventListener("click", () => {
      wheelDay.scrollTo({ top: (d - 1) * ITEM_H, behavior: "smooth" });
    });
    wheelDay.appendChild(item);
  }
  birthDay = clamped;
  wheelDay.scrollTop = (birthDay - 1) * ITEM_H;
  updateSelectedText();
}

function getMaxDays(month: number): number {
  if (wasmReady) return days_in_month_js(month);
  if (month === 2) return 29;
  if ([4, 6, 9, 11].includes(month)) return 30;
  return 31;
}

wheelMonth.addEventListener("scroll", () => {
  const next = Math.max(1, Math.min(12, Math.round(wheelMonth.scrollTop / ITEM_H) + 1));
  if (next !== lastMonthTick) {
    lastMonthTick = next;
    birthMonth = next;
    playTick();
    buildDayWheel(getMaxDays(birthMonth));
  }
});

wheelDay.addEventListener("scroll", () => {
  const max = getMaxDays(birthMonth);
  const next = Math.max(1, Math.min(max, Math.round(wheelDay.scrollTop / ITEM_H) + 1));
  if (next !== lastDayTick) {
    lastDayTick = next;
    birthDay = next;
    playTick();
    updateSelectedText();
  }
});

function launchConfetti(): void {
  const rect = confettiCanvas.getBoundingClientRect();
  confettiCanvas.width = rect.width || 360;
  confettiCanvas.height = rect.height || 640;
  const ctx = confettiCanvas.getContext("2d");
  if (!ctx) return;

  const colors = ["#2980d9", "#e84e95", "#f2c92b", "#32b55a", "#8c48c7", "#ea4c2b"];
  const pieces = Array.from({ length: 65 }, (_, i) => ({
    x: confettiCanvas.width * 0.5 + (Math.random() - 0.5) * 140,
    y: confettiCanvas.height * 0.25,
    vx: (Math.random() - 0.5) * 7,
    vy: -4 - Math.random() * 5,
    rot: Math.random() * Math.PI,
    vr: (Math.random() - 0.5) * 0.25,
    size: 5 + (i % 5),
    color: colors[i % colors.length],
  }));

  let frame = 0;
  const step = () => {
    frame += 1;
    ctx.clearRect(0, 0, confettiCanvas.width, confettiCanvas.height);
    for (const p of pieces) {
      p.x += p.vx;
      p.y += p.vy;
      p.vy += 0.22;
      p.rot += p.vr;
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(p.rot);
      ctx.fillStyle = p.color;
      ctx.fillRect(-p.size / 2, -p.size / 2, p.size, p.size * 0.6);
      ctx.restore();
    }
    if (frame < 120) {
      window.requestAnimationFrame(step);
    } else {
      ctx.clearRect(0, 0, confettiCanvas.width, confettiCanvas.height);
    }
  };
  window.requestAnimationFrame(step);
}

function runCheck(): void {
  ensureAudio();
  if (!wasmReady) return;
  const now = new Date();
  const res = check_birthday_js(
    birthMonth,
    birthDay,
    now.getMonth() + 1,
    now.getDate(),
    now.getFullYear(),
    inpName.value.trim() || undefined,
  ) as BirthdayResult;

  resultHeadline.textContent = res.headline;
  resultHeadline.classList.toggle("is-party", res.is_birthday);
  resultDetail.textContent = res.detail;
  resultDetail.hidden = !chkDays.checked || res.is_birthday;
  resultArea.hidden = false;

  if (res.is_birthday) {
    launchConfetti();
  }
}

function toggleDrawer(open?: boolean): void {
  drawerBackdrop.hidden = !(open ?? drawerBackdrop.hidden);
}

btnCheck.addEventListener("click", runCheck);
btnInfo.addEventListener("click", () => toggleDrawer(true));
btnClose.addEventListener("click", () => toggleDrawer(false));
drawerBackdrop.addEventListener("click", (ev) => {
  if (ev.target === drawerBackdrop) toggleDrawer(false);
});
chkBadge.addEventListener("change", () => {
  sketchBadge.hidden = !chkBadge.checked;
});
chkDays.addEventListener("change", () => {
  if (!resultArea.hidden) runCheck();
});
btnSetToday.addEventListener("click", () => {
  const now = new Date();
  birthMonth = now.getMonth() + 1;
  birthDay = now.getDate();
  lastMonthTick = birthMonth;
  lastDayTick = birthDay;
  wheelMonth.scrollTop = (birthMonth - 1) * ITEM_H;
  buildDayWheel(getMaxDays(birthMonth));
  toggleDrawer(false);
});
window.addEventListener("keydown", (ev) => {
  if (ev.key === "m" || ev.key === "M" || ev.key === "Escape" || ev.key === "?") {
    toggleDrawer();
  } else if (ev.key === "Enter" && drawerBackdrop.hidden) {
    runCheck();
  }
});

buildMonthWheel();
// Authentic sketch behavior: always opens at January 1
buildDayWheel(31);
wheelMonth.scrollTop = 0;
wheelDay.scrollTop = 0;

async function boot(): Promise<void> {
  await initWasm();
  wasmReady = true;
  tickRate = synth_sample_rate();
  tickPcm = synthesize_picker_tick_pcm_js();
}

void boot();
