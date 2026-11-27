"""Screenshots of the real UI with a mocked backend (fictional data).

    npx vite --config preview/vite.preview.config.ts      # other terminal
    python preview/shoot.py
"""
import os
from pathlib import Path

from playwright.sync_api import sync_playwright

OUT = Path(__file__).resolve().parent / "out"


def main():
    OUT.mkdir(exist_ok=True)
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chrome", headless=True)
        for scheme in ("light", "dark"):
            page = b.new_page(viewport={"width": 1180, "height": 800}, color_scheme=scheme, device_scale_factor=1.5)
            page.goto("http://localhost:1470/", wait_until="domcontentloaded", timeout=120000)
            page.wait_for_selector(".zone", timeout=120000)
            page.wait_for_timeout(400)
            page.screenshot(path=str(OUT / f"1-empty-{scheme}.png"))
            page.click(".side-old .zonebody")
            page.wait_for_selector(".side-old .fname")
            page.click(".side-new .zonebody")
            page.wait_for_selector(".setup", timeout=10000)
            page.wait_for_timeout(300)
            page.click("text=Options")
            page.wait_for_timeout(200)
            page.screenshot(path=str(OUT / f"2-setup-{scheme}.png"))
            page.click("text=Hide options")
            page.click(".side-old >> text=Change")
            page.wait_for_timeout(200)
            page.screenshot(path=str(OUT / f"2b-header-{scheme}.png"))
            page.click(".side-old >> text=Done")
            page.click("button.primary.big")
            page.wait_for_selector(".chrow", timeout=10000)
            page.wait_for_timeout(300)
            page.screenshot(path=str(OUT / f"3-results-{scheme}.png"))
            page.click(".pc:has-text('Status')")
            page.wait_for_timeout(300)
            page.screenshot(path=str(OUT / f"4-filter-{scheme}.png"))
            page.click(".card.add")
            page.wait_for_selector(".grid", timeout=10000)
            page.wait_for_timeout(200)
            page.screenshot(path=str(OUT / f"5-added-{scheme}.png"))
            page.click("text=Export report")
            page.wait_for_selector(".toast", timeout=5000)
            page.wait_for_timeout(200)
            page.screenshot(path=str(OUT / f"6-export-{scheme}.png"))
            page.close()
    print("saved", flush=True)
    os._exit(0)


if __name__ == "__main__":
    main()
