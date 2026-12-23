"""Drives the debugger page in Chromium, and saves a screenshot.

Usage: drive_page.py ADDRESS CHROMIUM OUTPUT.png KEY...
Each KEY is a Playwright key name, such as ArrowRight, d, or Shift+S. The program
must be running at ADDRESS. The keys act on the game that is open there, which may be
the owner's, so check first and use another `--address` for tests.
Needs the `playwright` package.
"""

import sys

from playwright.sync_api import sync_playwright


def main():
    address, chromium, output, *keys = sys.argv[1:]

    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=chromium, args=["--no-sandbox", "--disable-gpu"])
        page = browser.new_page(viewport={"width": 1440, "height": 860})
        page.on("pageerror", lambda error: print("error:", error))
        page.goto(address)
        page.wait_for_selector(".visit.on")

        for key in keys:
            page.keyboard.press(key)
            page.wait_for_timeout(150)

        print(page.inner_text("#position"), "|", page.inner_text("h1"))
        page.screenshot(path=output)
        browser.close()


if __name__ == "__main__":
    main()
