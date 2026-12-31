"""Compare the Worker with the native server: every address, byte for byte."""
import json
import re
import sys
from http.client import HTTPConnection, HTTPSConnection
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parent.parent.parent
STRICT = ["content-security-policy", "strict-transport-security", "x-content-type-options",
          "x-frame-options", "referrer-policy", "permissions-policy"]


def ask(origin, path, method="GET"):
    to = urlsplit(origin)
    connect = HTTPSConnection if to.scheme == "https" else HTTPConnection
    connection = connect(to.netloc, timeout=30)
    connection.request(method, path)
    response = connection.getresponse()
    body = response.read()
    connection.close()
    return response.status, {k.lower(): v for k, v in response.getheaders()}, body


def addresses():
    register = json.loads((ROOT / "site/src/data/experiment-register.json").read_text())
    assets = re.findall(r'"(/[\w.-]+)",\n', (ROOT / "server/src/assets.rs").read_text())
    assert len(assets) == 7, assets
    return ["/", "/experiments", "/results", "/charter", "/demo", "/results/index.json",
            "/robots.txt", "/healthz", "/styles/site.css",
            "/schemas/experiment-result.v1.schema.json", "/nope", "/experiments/nope",
            "/results/nope.json", *assets,
            *("/experiments/" + item["id"].lower() for item in register),
            *("/" + f.relative_to(ROOT).as_posix() for f in (ROOT / "results").rglob("*.json"))]


def main():
    native, worker = (origin.rstrip("/") for origin in sys.argv[1:3])
    paths = addresses()
    for path in paths:
        (status, headers, body), (w_status, w_headers, w_body) = ask(native, path), ask(worker, path)
        assert w_status == status, f"{path}: {w_status}, native says {status}"
        # The one thing the Worker adds: the offer to run an open test again.
        w_body, offers = re.subn(rb'<section id="rerun">.*?</section>', b"", w_body, flags=re.S)
        assert offers == (path == "/experiments/bl-004"), f"{path}: {offers} offers"
        assert w_body == body, f"{path}: the bytes differ"
        for name in ["content-type", "cache-control", "etag"]:
            assert w_headers.get(name) == headers.get(name), f"{path}: {name}"
        for name in STRICT:
            assert name in w_headers, f"{path}: no {name}"
        status, _, body = ask(worker, path, "HEAD")
        assert (status, body) == (w_status, b""), f"HEAD {path}"

    status, _, body = ask(worker, "/experiments/bl-001/run", "POST")
    assert status == 200 and "Positive — replicas converged" in body.decode(), "BL-001"
    assert ask(worker, "/experiments", "POST")[0] == 405

    for path, to in [("/results/", "/results"), ("/experiments/bl-001/?a=1", "/experiments/bl-001?a=1"),
                     ("//elsewhere.example/", "/elsewhere.example")]:
        status, headers, _ = ask(worker, path)
        assert (status, headers.get("location")) == (301, "https://lab.bundu.org" + to), (path, headers)
    print(f"{len(paths)} addresses are the same on the Worker and the native server")


if __name__ == "__main__":
    main()
