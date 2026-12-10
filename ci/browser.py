"""Real browser checks of the report produced by the release executable."""
import json
import os
from pathlib import Path
import subprocess
import sqlite3
import tempfile
from playwright.sync_api import sync_playwright, expect

assert os.environ.get("GITHUB_ACTIONS") == "true"
out = Path("browser-evidence").resolve()
out.mkdir(exist_ok=True)
binary = Path("target/release/repotidy").resolve()
with tempfile.TemporaryDirectory(prefix="repotidy-browser-") as temp:
    report = Path(temp) / "report.html"
    cmd = [str(binary), "report", "--demo", "--output", str(report)]
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
    assert result.returncode == 2, result.stderr
    assert report.is_file()
    original = report.read_bytes()
    assert subprocess.run(cmd, capture_output=True, timeout=20).returncode == 5
    assert report.read_bytes() == original
    db = Path(temp) / "history.db"
    connection = sqlite3.connect(db)
    connection.executescript("""
                    CREATE TABLE snapshot (
                        host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL,
                        observed_at INTEGER NOT NULL, payload TEXT NOT NULL,
                        PRIMARY KEY(host, actor, selection, observed_at)
                    );
                    PRAGMA application_id=1381255507;
                    PRAGMA user_version=1;
                """)
    payload={"scope":{"actor":{"host":"github.com","provider_id":1},"selection":2},"observed_at":123,"pages":1,"failure":None,"repositories":[{"id":{"host":"github.com","provider_id":4},"path":"fixture/historical-repo","fork":False,"archived":False}]}
    connection.execute("INSERT INTO snapshot VALUES (?,?,?,?,?)",("github.com","1","2",123,json.dumps(payload)))
    connection.commit()
    connection.close()
    historical = Path(temp) / "historical.html"
    history_cmd=[str(binary),"report","--db",str(db),"--actor","1","--selection","2","--output",str(historical)]
    assert subprocess.run(history_cmd,capture_output=True,timeout=20).returncode == 2
    wrong=Path(temp)/"wrong.html"
    assert subprocess.run([str(binary),"report","--db",str(db),"--actor","9","--selection","2","--output",str(wrong)],capture_output=True,timeout=20).returncode == 2
    assert not wrong.exists()
    checks = []
    with sync_playwright() as p:
        for name in ("chromium", "firefox", "webkit"):
            browser = getattr(p, name).launch()
            try:
                for width, height in ((1440, 900), (390, 844)):
                    context = browser.new_context(viewport={"width": width, "height": height}, color_scheme="light")
                    page = context.new_page()
                    errors, external = [], []
                    page.on("pageerror", lambda e: errors.append(str(e)))
                    page.on("request", lambda req: external.append(req.url) if req.url.startswith(("http://", "https://")) else None)
                    page.goto(report.as_uri(), wait_until="load")
                    expect(page.get_by_role("heading", name="Synthetic demonstration")).to_be_visible()
                    expect(page.locator("#authority")).to_contain_text("Not live authority")
                    expect(page.locator("#count")).to_have_text("2")
                    expect(page.locator("#coverage")).to_have_text("Partial")
                    expect(page.locator("#warning")).to_contain_text("RateLimited")
                    expect(page.get_by_role("row")).to_have_count(3)
                    expect(page.get_by_text("fixture/active-fork", exact=True)).to_be_visible()
                    expect(page.get_by_text("fixture/archived-project", exact=True)).to_be_visible()
                    assert page.locator("script").count() == 0
                    assert not external and not errors, (external, errors)
                    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 1")
                    page.screenshot(path=str(out / f"{name}-{width}.png"), full_page=True)
                    checks.append({"engine":name,"viewport":[width,height],"result":"passed","external_requests":len(external),"page_errors":len(errors)})
                    page.goto(historical.as_uri(),wait_until="load")
                    expect(page.get_by_role("heading",name="Historical inventory")).to_be_visible()
                    expect(page.locator("#authority")).to_contain_text("Not live authority")
                    expect(page.locator("#count")).to_have_text("1")
                    expect(page.locator("#coverage")).to_have_text("Complete within selected source scope")
                    expect(page.get_by_text("fixture/historical-repo",exact=True)).to_be_visible()
                    assert not external and not errors
                    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth + 1")
                    page.screenshot(path=str(out / f"{name}-{width}-historical.png"),full_page=True)
                    checks.append({"engine":name,"viewport":[width,height],"kind":"historical","result":"passed","external_requests":len(external),"page_errors":len(errors)})
                    context.close()
            finally:
                browser.close()
    (out / "results.json").write_text(json.dumps(checks,indent=2))
    (out / "report.html").write_bytes(original)
    (out / "historical.html").write_bytes(historical.read_bytes())
    print("RT_BROWSER_JOURNEYS", json.dumps(checks))
