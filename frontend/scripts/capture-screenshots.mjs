import { chromium } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const OUT_DIR = path.resolve(__dirname, "../../docs/screenshots");
const BASE_URL = "http://localhost:3000";

fs.mkdirSync(OUT_DIR, { recursive: true });

async function clearAnnotations(page) {
  await page.evaluate(() => {
    document.getElementById("pw-annotations")?.remove();
  });
}

async function addAnnotations(page, items) {
  await page.evaluate((annotations) => {
    document.getElementById("pw-annotations")?.remove();

    const root = document.createElement("div");
    root.id = "pw-annotations";
    Object.assign(root.style, {
      position: "fixed",
      inset: "0",
      pointerEvents: "none",
      zIndex: "99999",
      fontFamily: "system-ui, -apple-system, Segoe UI, sans-serif",
    });

    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("width", String(window.innerWidth));
    svg.setAttribute("height", String(window.innerHeight));
    Object.assign(svg.style, {
      position: "absolute",
      inset: "0",
      width: "100%",
      height: "100%",
    });
    root.appendChild(svg);
    document.body.appendChild(root);

    const vw = window.innerWidth;
    const vh = window.innerHeight;

    for (const item of annotations) {
      const el = document.querySelector(item.selector);
      if (!el) continue;

      const rect = el.getBoundingClientRect();
      const pad = item.pad ?? 6;
      const fx = rect.left - pad;
      const fy = rect.top - pad;
      const fw = rect.width + pad * 2;
      const fh = rect.height + pad * 2;

      // Highlight box
      const box = document.createElement("div");
      Object.assign(box.style, {
        position: "fixed",
        left: `${fx}px`,
        top: `${fy}px`,
        width: `${fw}px`,
        height: `${fh}px`,
        border: "2.5px dashed #4f46e5",
        borderRadius: "12px",
        backgroundColor: "rgba(79, 70, 229, 0.06)",
        boxShadow: "0 0 0 4px rgba(255, 255, 255, 0.65)",
      });
      root.appendChild(box);

      // Callout pill
      const pill = document.createElement("div");
      Object.assign(pill.style, {
        position: "fixed",
        display: "inline-flex",
        alignItems: "center",
        gap: "8px",
        maxWidth: "330px",
        padding: "8px 14px",
        borderRadius: "10px",
        backgroundColor: "#1e1b4b",
        color: "#ffffff",
        fontSize: "13px",
        fontWeight: "600",
        lineHeight: "1.35",
        boxShadow: "0 10px 25px -5px rgba(15, 23, 42, 0.45)",
        border: "1px solid rgba(129, 140, 248, 0.45)",
      });

      const badge = document.createElement("span");
      badge.textContent = String(item.num);
      Object.assign(badge.style, {
        display: "inline-flex",
        alignItems: "center",
        justifyContent: "center",
        flexShrink: "0",
        width: "22px",
        height: "22px",
        borderRadius: "9999px",
        backgroundColor: "#f59e0b",
        color: "#1e1b4b",
        fontSize: "12px",
        fontWeight: "800",
      });

      const text = document.createElement("span");
      text.textContent = item.label;
      pill.appendChild(badge);
      pill.appendChild(text);
      root.appendChild(pill);

      const pRect = pill.getBoundingClientRect();
      const gap = item.gap ?? 18;
      let px = fx;
      let py = fy - pRect.height - gap;
      let tx = fx + fw / 2;
      let ty = fy;
      let cx = px + pRect.width / 2;
      let cy = py + pRect.height;

      if (item.pos === "bottom") {
        px = fx + (item.offsetX ?? 0);
        py = fy + fh + gap;
        tx = fx + fw / 2;
        ty = fy + fh;
        cx = px + pRect.width / 2;
        cy = py;
      } else if (item.pos === "right") {
        px = fx + fw + gap;
        py = fy + (item.offsetY ?? 0);
        tx = fx + fw;
        ty = fy + Math.min(fh / 2, 40);
        cx = px;
        cy = py + pRect.height / 2;
      } else if (item.pos === "left") {
        px = fx - pRect.width - gap;
        py = fy + (item.offsetY ?? 60);
        tx = fx;
        ty = fy + 80;
        cx = px + pRect.width;
        cy = py + pRect.height / 2;
      } else {
        // top
        px = fx + (item.offsetX ?? 0);
        py = fy - pRect.height - gap;
      }

      px = Math.max(16, Math.min(px, vw - pRect.width - 16));
      py = Math.max(16, Math.min(py, vh - pRect.height - 16));
      pill.style.left = `${px}px`;
      pill.style.top = `${py}px`;

      // Recompute connector endpoint after clamping
      if (item.pos === "bottom") {
        cx = px + pRect.width / 2;
        cy = py;
      } else if (item.pos === "right") {
        cx = px;
        cy = py + pRect.height / 2;
      } else if (item.pos === "left") {
        cx = px + pRect.width;
        cy = py + pRect.height / 2;
      } else {
        cx = px + pRect.width / 2;
        cy = py + pRect.height;
      }

      const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
      line.setAttribute("x1", String(cx));
      line.setAttribute("y1", String(cy));
      line.setAttribute("x2", String(tx));
      line.setAttribute("y2", String(ty));
      line.setAttribute("stroke", "#4f46e5");
      line.setAttribute("stroke-width", "2.5");
      line.setAttribute("stroke-dasharray", "5,4");
      svg.appendChild(line);

      const dot = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      dot.setAttribute("cx", String(tx));
      dot.setAttribute("cy", String(ty));
      dot.setAttribute("r", "4.5");
      dot.setAttribute("fill", "#f59e0b");
      dot.setAttribute("stroke", "#1e1b4b");
      dot.setAttribute("stroke-width", "1.5");
      svg.appendChild(dot);
    }
  }, items);
}

async function main() {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 2,
  });
  const page = await context.newPage();

  // 1. One-time Welcome Onboarding
  await page.goto(BASE_URL, { waitUntil: "networkidle" });
  await page.evaluate(() => window.localStorage.clear());
  await page.reload({ waitUntil: "networkidle" });
  await page.waitForSelector('[data-testid="welcome-onboarding"]');

  await addAnnotations(page, [
    {
      num: 1,
      selector: '[data-testid="domain-card-dev"]',
      label: "One-time domain focus (avoids blind scraping & rate limits)",
      pos: "left",
      gap: 18,
      offsetY: 20,
    },
    {
      num: 2,
      selector: '[data-testid="onboarding-location-input"]',
      label: "Target location & selectable platforms",
      pos: "bottom",
      gap: 16,
    },
    {
      num: 3,
      selector: '[data-testid="start-focused-search"]',
      label: "Launches one focused scrape & persists choice",
      pos: "bottom",
      gap: 16,
      offsetX: -60,
    },
  ]);

  await page.screenshot({
    path: path.join(OUT_DIR, "01-welcome-onboarding.png"),
  });

  // 2. Dashboard with Rust WASM DDD Filtering
  await clearAnnotations(page);
  await page.evaluate(() => {
    window.localStorage.setItem(
      "jobseekr_domain_focus",
      JSON.stringify({
        domainId: "dev",
        label: "Développement & Software",
        query: "développeur",
        location: "France",
        platforms: ["linkedin", "free_work", "hello_work", "meteojob"],
      })
    );
  });
  await page.reload({ waitUntil: "networkidle" });
  await page.waitForSelector('[data-testid="job-card"]');
  await page.waitForFunction(() =>
    document.querySelector('[data-testid="wasm-badge"]')?.textContent?.includes("WASM DDD")
  );

  await addAnnotations(page, [
    {
      num: 1,
      selector: '[data-testid="active-domain-pill"]',
      label: "Active domain focus (changeable anytime)",
      pos: "bottom",
      gap: 10,
      offsetX: -80,
    },
    {
      num: 2,
      selector: '[data-testid="wasm-badge"]',
      label: "Sub-millisecond Rust WASM DDD filtering",
      pos: "bottom",
      gap: 10,
      offsetX: 30,
    },
    {
      num: 3,
      selector: '[data-testid="platform-filters"]',
      label: "Live faceted filters across 8 platforms",
      pos: "right",
      gap: 24,
      offsetY: -8,
    },
  ]);

  await page.screenshot({
    path: path.join(OUT_DIR, "02-dashboard-wasm-filters.png"),
  });

  // 3. Job Detail Drawer
  await clearAnnotations(page);
  await page.locator('[data-testid="job-card"]').nth(2).click();
  await page.waitForSelector('[role="dialog"]');
  await page.waitForTimeout(200);

  await addAnnotations(page, [
    {
      num: 1,
      selector: '[role="dialog"]',
      label: "Normalized domain offer: contract, skills, remote policy & direct apply link",
      pos: "left",
      gap: 24,
      offsetY: 120,
    },
  ]);

  await page.screenshot({
    path: path.join(OUT_DIR, "03-job-detail-drawer.png"),
  });

  await browser.close();
  console.log("Screenshots saved to", OUT_DIR);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
