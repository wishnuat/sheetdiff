"""Record the Sheetdiff tutorial video headlessly from the real UI (mocked backend, fictional data).

    npx vite --config preview/vite.preview.config.ts      # other terminal
    python demo-video/record.py
"""
import os
import shutil
import subprocess
import time
from pathlib import Path

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
OUT = HERE / "out"

CAPTION = """([step, text]) => {
  let el = document.getElementById('cap');
  if (!el) {
    el = document.createElement('div'); el.id = 'cap';
    el.style.cssText = 'position:fixed;left:50%;bottom:28px;transform:translateX(-50%);z-index:99;max-width:860px;text-align:center;'
      + 'background:rgba(17,19,23,.92);color:#fff;padding:12px 22px;border-radius:12px;font:600 18px Segoe UI,system-ui;'
      + 'box-shadow:0 10px 30px rgba(0,0,0,.35);transition:opacity .25s;pointer-events:none';
    document.body.appendChild(el);
  }
  el.style.opacity = text ? 1 : 0;
  if (text) el.innerHTML = (step ? '<span style="color:#7dd3fc;font-size:12px;letter-spacing:.08em;display:block;margin-bottom:4px">' + step + '</span>' : '') + text;
}"""

CURSOR = """() => {
  const c = document.createElement('div'); c.id = 'cur';
  c.innerHTML = '<svg viewBox="0 0 24 24" width="22" height="22"><path d="M3 2l7.5 19 2.6-7.9L21 10.5z" fill="#fff" stroke="#000" stroke-width="1.3" stroke-linejoin="round"/></svg>';
  c.style.cssText = 'position:fixed;left:0;top:0;z-index:100;pointer-events:none;transition:transform .35s cubic-bezier(.3,.7,.3,1);filter:drop-shadow(0 1px 2px rgba(0,0,0,.5));transform:translate(590px,420px)';
  document.body.appendChild(c);
  window.cur = (x, y) => { c.style.transform = `translate(${x}px, ${y}px)`; };
}"""


def main():
    OUT.mkdir(exist_ok=True)
    for f in OUT.glob("*.webm"):
        f.unlink()
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome", headless=True)
        ctx = b.new_context(viewport={"width": 1180, "height": 760}, color_scheme="light",
                            record_video_dir=str(OUT), record_video_size={"width": 1180, "height": 760})
        page = ctx.new_page()
        t0 = time.time()
        page.goto("http://localhost:1470/", wait_until="domcontentloaded", timeout=120000)
        page.wait_for_selector(".zone", timeout=120000)
        page.evaluate(CURSOR)
        page.wait_for_timeout(400)
        skip = max(0.0, time.time() - t0 - 0.3)
        cap = lambda step, text: page.evaluate(CAPTION, [step, text])

        def move(sel, wait=450):
            bb = page.locator(sel).first.bounding_box()
            x, y = bb["x"] + bb["width"] / 2, bb["y"] + bb["height"] / 2
            page.evaluate("([x, y]) => cur(x, y)", [x, y])
            page.mouse.move(x, y, steps=6)
            page.wait_for_timeout(wait)

        def click(sel):
            move(sel)
            page.locator(sel).first.click()
            page.wait_for_timeout(300)

        cap("Sheetdiff", "Last month's catalogue vs this month's. What changed?")
        page.wait_for_timeout(2400)
        cap("Step 1", "Drop the old and the new version, or browse")
        click(".side-old .zonebody")
        page.wait_for_selector(".side-old .fname")
        page.wait_for_timeout(500)
        click(".side-new .zonebody")
        page.wait_for_selector(".setup", timeout=10000)
        cap("", "Title rows are skipped and the header is found automatically")
        page.wait_for_timeout(2200)
        cap("Step 2", "It suggests the column that identifies each row: SKU, 100 % unique")
        move(".kchip.on", 2600)
        click("button.primary.big")
        page.wait_for_selector(".chrow", timeout=10000)
        cap("Step 3", "Rows are matched by key, so sorting or inserting rows is never a 'change'")
        page.wait_for_timeout(2600)
        page.mouse.wheel(0, 420)
        cap("", "Every changed cell: old value → new value")
        page.wait_for_timeout(2600)
        cap("", "Which columns changed most? Click one to filter")
        click(".pc:has-text('Status')")
        page.wait_for_timeout(2400)
        page.mouse.wheel(0, -900)
        page.wait_for_timeout(300)
        cap("", "New and removed rows, side by side with the totals")
        click(".card.add")
        page.wait_for_timeout(2200)
        cap("Step 4", "Export a colour-coded Excel report to share")
        click("text=Export report")
        page.wait_for_timeout(3000)
        cap("", "")
        page.wait_for_timeout(400)
        video = page.video.path()
        ctx.close()  # the video is only finalized when the context closes

    webm = OUT / "raw.webm"
    shutil.move(video, webm)
    mp4, gif = OUT / "sheetdiff-demo.mp4", OUT / "sheetdiff-demo.gif"
    ff = ["ffmpeg", "-y", "-loglevel", "error"]
    subprocess.run(ff + ["-i", str(webm), "-ss", f"{skip:.2f}", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "21", "-preset", "fast", "-movflags", "+faststart", str(mp4)], check=True)
    subprocess.run(ff + ["-i", str(mp4), "-vf", "fps=12,scale=880:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=bayer:bayer_scale=4", str(gif)], check=True)
    for f in (mp4, gif):
        print(f"{f}  {f.stat().st_size / 1e6:.1f} MB", flush=True)
    os._exit(0)


if __name__ == "__main__":
    main()
