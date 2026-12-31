import "./styles.css";

const GUTTER_PX = 15;
const STORAGE_KEY = "one-bad-app:ibeltbuckle:custom-slides";

const params = new URLSearchParams(window.location.search);
const shell = document.getElementById("shell")!;
const screen = document.getElementById("screen")!;
const track = document.getElementById("track")!;
const sketchBadge = document.getElementById("sketch-badge")!;
const drawerBackdrop = document.getElementById("drawer-backdrop")!;
const btnClose = document.getElementById("btn-close")!;
const chkFrame = document.getElementById("chk-frame") as HTMLInputElement;
const chkBadge = document.getElementById("chk-badge") as HTMLInputElement;
const fileCustom = document.getElementById("file-custom") as HTMLInputElement;
const btnClearCustom = document.getElementById("btn-clear-custom")!;

if (params.get("frame") === "iphone") {
  shell.classList.add("framed");
  chkFrame.checked = true;
}
if (params.get("badge") === "1") {
  sketchBadge.hidden = false;
  chkBadge.checked = true;
}

let index = 0;
let dragging = false;
let startX = 0;
let lastX = 0;
let startTime = 0;
let currentOffset = 0;
let tapTimes: number[] = [];
let cornerTimer: number | null = null;

function slideCount(): number {
  return track.children.length;
}

function slideStride(): number {
  return screen.clientWidth + GUTTER_PX;
}

function applyTransform(px: number, animate: boolean): void {
  track.classList.toggle("animating", animate);
  track.style.transform = `translate3d(${px}px, 0, 0)`;
}

function goTo(next: number, animate = true): void {
  const max = Math.max(0, slideCount() - 1);
  index = Math.max(0, Math.min(max, next));
  currentOffset = -index * slideStride();
  applyTransform(currentOffset, animate);
}

function loadCustomSlides(): string[] {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function appendCustomSlide(dataUrl: string): void {
  const sec = document.createElement("section");
  sec.className = "slide slide-black slide-custom";
  const img = document.createElement("img");
  img.src = dataUrl;
  img.alt = "Custom belt buckle";
  sec.appendChild(img);
  track.appendChild(sec);
}

for (const url of loadCustomSlides()) {
  appendCustomSlide(url);
}

function toggleDrawer(open?: boolean): void {
  drawerBackdrop.hidden = !(open ?? drawerBackdrop.hidden);
}

screen.addEventListener("pointerdown", (ev) => {
  if (!drawerBackdrop.hidden) return;
  const now = performance.now();

  if (ev.clientX <= 96 && ev.clientY <= 96) {
    cornerTimer = window.setTimeout(() => {
      cornerTimer = null;
      toggleDrawer(true);
    }, 600);
  }

  tapTimes.push(now);
  tapTimes = tapTimes.filter((t) => now - t < 550);
  if (tapTimes.length >= 3) {
    tapTimes = [];
    toggleDrawer(true);
    return;
  }

  dragging = true;
  startX = ev.clientX;
  lastX = ev.clientX;
  startTime = now;
  screen.classList.add("dragging");
  screen.setPointerCapture(ev.pointerId);
});

screen.addEventListener("pointermove", (ev) => {
  if (!dragging) return;
  if (Math.abs(ev.clientX - startX) > 10 && cornerTimer !== null) {
    window.clearTimeout(cornerTimer);
    cornerTimer = null;
  }
  lastX = ev.clientX;
  const dx = ev.clientX - startX;
  const maxOffset = -(slideCount() - 1) * slideStride();
  let candidate = currentOffset + dx;

  // Classic iOS rubber-band overscroll resistance
  if (candidate > 0) {
    candidate *= 0.32;
  } else if (candidate < maxOffset) {
    candidate = maxOffset + (candidate - maxOffset) * 0.32;
  }
  applyTransform(candidate, false);
});

function endDrag(): void {
  if (cornerTimer !== null) {
    window.clearTimeout(cornerTimer);
    cornerTimer = null;
  }
  if (!dragging) return;
  dragging = false;
  screen.classList.remove("dragging");

  const dx = lastX - startX;
  const dt = Math.max(1, performance.now() - startTime);
  const velocity = dx / dt; // px/ms
  const threshold = screen.clientWidth * 0.2;

  if (dx < -threshold || velocity < -0.45) {
    goTo(index + 1, true);
  } else if (dx > threshold || velocity > 0.45) {
    goTo(index - 1, true);
  } else {
    goTo(index, true);
  }
}

screen.addEventListener("pointerup", endDrag);
screen.addEventListener("pointercancel", endDrag);

window.addEventListener("resize", () => goTo(index, false));
window.addEventListener("keydown", (ev) => {
  if (ev.key === "ArrowRight") goTo(index + 1, true);
  else if (ev.key === "ArrowLeft") goTo(index - 1, true);
  else if (ev.key === "m" || ev.key === "M" || ev.key === "Escape" || ev.key === "?") {
    toggleDrawer();
  }
});

btnClose.addEventListener("click", () => toggleDrawer(false));
drawerBackdrop.addEventListener("click", (ev) => {
  if (ev.target === drawerBackdrop) toggleDrawer(false);
});
chkFrame.addEventListener("change", () => {
  shell.classList.toggle("framed", chkFrame.checked);
  goTo(index, false);
});
chkBadge.addEventListener("change", () => {
  sketchBadge.hidden = !chkBadge.checked;
});

fileCustom.addEventListener("change", () => {
  const file = fileCustom.files?.[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    const dataUrl = typeof reader.result === "string" ? reader.result : "";
    if (!dataUrl) return;
    appendCustomSlide(dataUrl);
    try {
      const next = [...loadCustomSlides(), dataUrl];
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      // Quota exceeded — slide still works in memory for this session
    }
    goTo(slideCount() - 1, true);
    toggleDrawer(false);
  };
  reader.readAsDataURL(file);
  fileCustom.value = "";
});

btnClearCustom.addEventListener("click", () => {
  for (const el of Array.from(track.querySelectorAll(".slide-custom"))) {
    el.remove();
  }
  window.localStorage.removeItem(STORAGE_KEY);
  goTo(0, true);
});

goTo(0, false);
