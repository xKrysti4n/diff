"""Run with Python 3, Playwright and Chrome. All requests use local fixtures."""

import re
from pathlib import Path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
ORIGIN = "https://getdiff.pages.dev"
RELEASES = "https://github.com/xKrysti4n/diff/releases/latest/download/"
CSP = next(
    line.split(": ", 1)[1]
    for line in (SITE / "_headers").read_text().splitlines()
    if "Content-Security-Policy:" in line
)


def check_docs(browser):
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    for path in re.findall(r'(?:\]\(|(?:src|srcset|href)=")(\./[^")#]+)', readme):
        assert (ROOT / path).exists(), path
    for asset in ["Setup.exe", "Portable.zip"]:
        assert RELEASES + "diff-companion-win-" + asset in readme
    html = (SITE / "index.html").read_text(encoding="utf-8")
    for anchor in re.findall(r"https://getdiff\.pages\.dev/#([\w-]+)", readme):
        assert f'id="{anchor}"' in html, anchor
    for route in ["/champions", "/summoners", "/wrapped", "/privacy", "/install"]:
        assert f'href="{route}"' in html, route

    # Inspect the actual picture elements before GitHub rewrites the asset URLs.
    page = browser.new_page()
    page.goto((SITE / "index.html").as_uri())
    pictures = re.findall(r"<picture>.*?</picture>", readme, re.DOTALL)
    page.set_content(f'<base href="{ROOT.as_uri()}/">' + "".join(pictures))
    for theme, motion, hero, hud in [
        ("light", "no-preference", "morning.gif", "tab.gif"),
        ("dark", "no-preference", "night.gif", "tab.gif"),
        ("dark", "reduce", "og-image.png", "tab.webp"),
    ]:
        page.emulate_media(color_scheme=theme, reduced_motion=motion)
        for i, name in enumerate([hero, hud]):
            expect(page.locator("picture img").nth(i)).to_have_js_property(
                "currentSrc", (ROOT / ("site" if name == "og-image.png" else ".github/art") / name).as_uri()
            )
    page.close()

    page = browser.new_page(java_script_enabled=False, viewport={"width": 360, "height": 780})
    page.goto((SITE / "index.html").as_uri())
    expect(page.locator("#navigation")).to_be_visible()
    expect(page.locator(".intro .primary")).to_be_visible()
    expect(page.locator("#screenshot")).to_be_visible()
    page.close()


def check_page(browser, *, width, height, dpi, release):
    mobile = width <= 700
    page = browser.new_page(
        viewport={"width": width, "height": height},
        device_scale_factor=dpi,
        has_touch=mobile,
        reduced_motion="reduce" if mobile else "no-preference",
    )
    page.set_default_timeout(4500)
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))

    def respond(route):
        url = urlsplit(route.request.url)
        if url.hostname == "api.github.com":
            if release == "github":
                return route.fulfill(json={"tag_name": "v1.2.3"})
            return route.fulfill(status=503)
        if url.path == "/latest":
            if release == "manifest":
                return route.fulfill(json={"version": "1.2.3"})
            return route.fulfill(status=503)
        path = (SITE / (url.path.lstrip("/") or "index.html")).resolve()
        if url.hostname == "getdiff.pages.dev" and path.is_relative_to(SITE) and path.is_file():
            return route.fulfill(path=path, headers={"Content-Security-Policy": CSP})
        errors.append(route.request.url)
        return route.abort()

    page.route("**/*", respond)
    page.clock.set_fixed_time("2026-06-18T15:00:00")
    page.goto(ORIGIN)
    page.evaluate("document.fonts.ready")
    find = page.locator
    expect(find("#version")).to_have_text("Releases" if release == "offline" else "v1.2.3")
    for asset, count in [("Setup.exe", 2), ("Portable.zip", 1)]:
        url = RELEASES + "diff-companion-win-" + asset
        expect(find(f'a[href="{url}"]')).to_have_count(count)
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    expect(find("#time")).to_have_text("Sunset")
    find("#prev").click()
    expect(find("#time")).to_have_text("Morning")
    find("#next-time").click()
    find("#next-time").click()
    expect(find("#time")).to_have_text("Night")
    find("#view").click()
    expect(find("#wallpaper")).to_have_attribute("download", "diff-night.webp")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.keyboard.press("Escape")
    expect(find("h1")).to_be_visible()
    if mobile:
        expect(find("#motion")).to_have_accessible_name("Play animation")
        find("#menu").tap()
        expect(find("#navigation")).to_be_visible()
        expect(find("#navigation a").first).to_be_focused()
        page.keyboard.press("Escape")
    else:
        page.evaluate("scrollTo({top:innerHeight * .5,behavior:'instant'})")
        expect(find(".landscape")).to_have_attribute("style", re.compile("clip-path"))

    find('[data-screen="champion"]').click()
    find("#screenshot").click()
    expect(find("#zoom img")).to_have_attribute("src", ORIGIN + "/img/champion.webp")
    page.keyboard.press("Escape")
    page.keyboard.press("Control+k")
    find("#palette input").fill("draft")
    page.keyboard.press("Enter")
    expect(page).to_have_url(ORIGIN + "/#draft")
    for button in find("#picks button").all():
        button.click()
        expect(find("#pick")).to_have_text(button.inner_text())
        parts = [int(s.split("%")[0]) for s in find(".legend span").all_inner_texts()]
        assert sum(parts) == 100
    find("#sync").click()
    expect(find("#sync")).to_contain_text("Yasuo")
    find("#picks button").first.click()
    expect(find("#sync")).to_have_text("Simulate sync")

    hud = find(".hud-card")
    if mobile:
        find("#pin").tap()
        expect(hud).to_have_attribute("aria-hidden", "false")
        find("#pin").tap()
    else:
        find("#peek").hover()
        page.mouse.down()
        expect(hud).to_have_attribute("aria-hidden", "false")
        page.mouse.up()
        expect(hud).to_have_attribute("aria-hidden", "true")
        find("#peek").focus()
        page.keyboard.down("Tab")
        expect(hud).to_have_attribute("aria-hidden", "false")
        expect(find("#pin")).to_be_focused()
        page.keyboard.up("Tab")
    expect(hud).to_have_attribute("aria-hidden", "true")
    initial = find("#choices").inner_text()
    find("#reroll").click()
    assert find("#choices").inner_text() != initial
    expect(find('#choices [aria-pressed="true"]')).to_have_count(1)
    find("#toggle-desktop").click()
    expect(find("#desktop small")).to_have_text("Closed")
    find("summary").click()
    page.get_by_role("button", name="Scoop").click()
    expect(find("code")).to_contain_text("scoop bucket add")
    page.get_by_role("button", name="PowerShell").click()
    expect(find("code")).to_have_text("irm https://getdiff.pages.dev/install | iex")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert page.evaluate("Array.from(document.images).every(i => !i.src || i.naturalWidth)")
    assert not errors, errors
    page.close()
    print(f"Passed {width}x{height} at {dpi}x, release source {release}")


if __name__ == "__main__":
    with sync_playwright() as playwright:
        chrome = playwright.chromium.launch(channel="chrome")
        check_docs(chrome)
        check_page(chrome, width=1440, height=900, dpi=1, release="manifest")
        check_page(chrome, width=1024, height=768, dpi=1.5, release="github")
        check_page(chrome, width=390, height=844, dpi=3, release="offline")
        check_page(chrome, width=320, height=660, dpi=2, release="manifest")
        chrome.close()
