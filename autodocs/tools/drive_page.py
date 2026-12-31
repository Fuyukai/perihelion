"""Drives the debugger page in Chromium, and saves a screenshot.

Usage: drive_page.py ADDRESS CHROMIUM OUTPUT.png KEY...
If the game is on the page as well (`--browser`), it is started first.
Each KEY is a Playwright key name, such as ArrowRight, d, or Shift+S. The program
must be running at ADDRESS with `--debugger`. The keys act on the game that is open there, which may be
the owner's, so check first and use another `--address` for tests.
Needs the `playwright` package.
"""

import sys

from playwright.sync_api import sync_playwright


# WebGL without a graphics card.
ARGUMENTS = ["--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"]


def main():
    address, chromium, output, *keys = sys.argv[1:]

    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=chromium, args=ARGUMENTS)
        page = browser.new_page(viewport={"width": 1440, "height": 860})
        page.on("pageerror", lambda error: print("error:", error))
        page.goto(address)
        page.wait_for_selector(".visit.on")

        if page.locator("#player").count():
            page.click("#cover button:not([hidden])")
            page.wait_for_timeout(3000)
            page.locator("#player canvas").evaluate("canvas => canvas.blur()")

        for key in keys:
            page.keyboard.press(key)
            page.wait_for_timeout(150)

        print(page.inner_text("#position"), "|", page.inner_text("h1"))
        page.screenshot(path=output)
        browser.close()


if __name__ == "__main__":
    main()
