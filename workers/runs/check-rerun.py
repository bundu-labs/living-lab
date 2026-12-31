"""Press the button as a visitor does: both Workers running, a real sandbox, the real test."""
import sys
from http.client import HTTPConnection
from urllib.parse import urlsplit

PAGE = "/experiments/bl-004"


def ask(origin, path, method="GET", **headers):
    connection = HTTPConnection(urlsplit(origin).netloc, timeout=120)
    connection.request(method, path, headers={k.replace("_", "-"): v for k, v in headers.items()})
    response = connection.getresponse()
    body = response.read().decode()
    connection.close()
    return response.status, response.getheader("location"), body


def main():
    origin = sys.argv[1].rstrip("/")
    status, _, body = ask(origin, PAGE)
    assert status == 200 and f'action="{PAGE}/rerun"' in body, "no button on the page"

    # Refused before anything starts.
    assert ask(origin, PAGE + "/rerun", "POST", sec_fetch_site="cross-site")[0] == 403
    assert ask(origin, "/experiments/bl-008/rerun", "POST")[0] == 405
    assert ask(origin, PAGE + "/rerun")[0] == 404
    assert ask(origin, "/runs/ffff")[0] == 404
    assert ask(origin, "/runs/not-an-id")[0] == 404

    status, page, body = ask(origin, PAGE + "/rerun", "POST", sec_fetch_site="same-origin")
    assert status == 303 and page.startswith("/runs/"), (status, page, body[-2000:])
    status, _, body = ask(origin, page)
    assert status == 200 and "Your run matches the published result" in body, body[-4000:]
    assert body.count("19205 of 19205") == 2, "the two results are not side by side"
    assert "every_check_held" in body, "what the test printed is missing"
    assert "<h2>Errors</h2>" not in body, "the test printed an error"
    print(f"BL-004 ran in a sandbox and matched: {page}")

    # The visitor's own limit: three starts in a clock minute. The minute can turn over between two
    # starts, so a refusal comes at the fourth start or, at the latest, at the seventh.
    for start in range(2, 8):
        status, _, body = ask(origin, PAGE + "/rerun", "POST")
        if status == 429:
            break
        assert status == 303, (status, body[-2000:])
    assert status == 429 and start >= 4, f"start {start} was answered with {status}"
    assert "Please wait a minute" in body, body[-2000:]
    print(f"Start {start} is refused, with a page that says why")


if __name__ == "__main__":
    main()
