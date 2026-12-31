import "./launcher.css";

const clockEl = document.getElementById("clock");
const chkFrame = document.getElementById("chk-frame") as HTMLInputElement | null;
const chkBadge = document.getElementById("chk-badge") as HTMLInputElement | null;
const tiles = document.querySelectorAll<HTMLAnchorElement>(".app-tile[data-app]");

function updateClock(): void {
  if (!clockEl) return;
  const now = new Date();
  clockEl.textContent = now.toLocaleTimeString([], {
    hour: "numeric",
    minute: "2-digit",
  });
}

function updateLinks(): void {
  const qs = new URLSearchParams();
  if (chkFrame?.checked) qs.set("frame", "iphone");
  if (chkBadge?.checked) qs.set("badge", "1");
  const suffix = qs.toString() ? `?${qs.toString()}` : "";

  for (const tile of tiles) {
    const app = tile.dataset.app;
    if (app) {
      tile.href = `./${app}/index.html${suffix}`;
    }
  }
}

updateClock();
window.setInterval(updateClock, 15_000);

// Default to frameless inside native Android WebView
const isNative = Boolean(
  (
    window as unknown as { OneBadAppAndroid?: { isNativeAndroid?: () => boolean } }
  ).OneBadAppAndroid?.isNativeAndroid?.(),
);
if (isNative && chkFrame && chkBadge) {
  chkFrame.checked = false;
  chkBadge.checked = false;
}

chkFrame?.addEventListener("change", updateLinks);
chkBadge?.addEventListener("change", updateLinks);
updateLinks();
