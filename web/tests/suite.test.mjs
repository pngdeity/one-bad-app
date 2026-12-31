import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "..", "..");
const webDir = resolve(root, "web");

const htmlPages = [
  "index.html",
  "hole/index.html",
  "iscale/index.html",
  "ibeltbuckle/index.html",
  "birthday/index.html",
];

const iconFiles = ["hole.svg", "iscale.svg", "ibeltbuckle.svg", "birthday.svg"];

test("all 5 suite HTML entrypoints exist with relative asset links", () => {
  for (const rel of htmlPages) {
    const path = resolve(webDir, rel);
    assert.equal(existsSync(path), true, `missing ${rel}`);
    const html = readFileSync(path, "utf8");
    assert.equal(html.includes('src="/assets/'), false, `${rel} uses root-absolute /assets/ src`);
    assert.equal(html.includes('href="/assets/'), false, `${rel} uses root-absolute /assets/ href`);
    assert.equal(html.includes('<script type="module"'), true, `${rel} missing module script`);
  }
});

test("all 4 SVG app icons exist and have valid SVG envelopes", () => {
  for (const icon of iconFiles) {
    const path = resolve(webDir, "public/icons", icon);
    assert.equal(existsSync(path), true, `missing icon ${icon}`);
    const svg = readFileSync(path, "utf8");
    assert.equal(svg.includes("<svg"), true, `${icon} missing <svg>`);
    assert.equal(svg.includes("</svg>"), true, `${icon} missing closing </svg>`);
    assert.equal(svg.includes('viewBox="0 0 120 120"'), true, `${icon} unexpected viewBox`);
  }
});

test("manifest.webmanifest is valid JSON with icons", () => {
  const raw = readFileSync(resolve(webDir, "public/manifest.webmanifest"), "utf8");
  const manifest = JSON.parse(raw);
  assert.equal(typeof manifest.name, "string");
  assert.equal(Array.isArray(manifest.icons), true);
  assert.equal(manifest.icons.length > 0, true);
});

test("built web/dist bundle is valid when present", (t) => {
  const distDir = resolve(webDir, "dist");
  if (!existsSync(distDir)) {
    t.skip("web/dist not built yet (CI node job runs without Rust/WASM)");
    return;
  }
  for (const rel of htmlPages) {
    assert.equal(existsSync(resolve(distDir, rel)), true, `missing dist/${rel}`);
  }
  for (const icon of iconFiles) {
    assert.equal(existsSync(resolve(distDir, "icons", icon)), true, `missing dist/icons/${icon}`);
  }
});
